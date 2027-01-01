//! The windows that the wired show: a warning, a question, some keys or the choices of a scene. The hotel keeps their settings apart
//! from those of the wired. The contracts have theirs too, but only the player can set them up.

use std::collections::HashMap;

use plugins::packets::Fields;
use plugins::prelude::*;

const DIALOG: &str = "wf_ui_";
const CONTRACT: &str = "wf_contract_";

const NOTIFICATION: i16 = 0;
const WARNING: i16 = 1;
const CONFIRMATION: i16 = 2;
const KEYBOARD: i16 = 3;
const SCENE: i16 = 5;

/// What the hotel answers when another scene of the room has the same identifier.
pub const TAKEN: i32 = 24;
/// The trigger that waits for what is answered in a window.
const WAITS_FOR_AN_ANSWER: &str = "wf_trg_ui_input";
const MOST_LETTERS: usize = 40;

pub fn is_dialog(class: &str) -> bool {
    class.starts_with(DIALOG)
}

pub fn is_contract(class: &str) -> bool {
    class.starts_with(CONTRACT)
}

/// Goes past the settings of a window. Nothing when they are not whole, or of a window that is not known.
fn pass(fields: &mut Fields) -> Option<()> {
    let (kind, _group, _title) = fields.take::<(i16, String, String)>()?;
    match kind {
        NOTIFICATION => fields.take::<(String, String)>().map(drop),
        CONFIRMATION => fields.take::<(String, String, String)>().map(drop),
        WARNING => {
            let (_body, _button, has_second) = fields.take::<(String, String, bool)>()?;
            if has_second { fields.take::<String>().map(drop) } else { Some(()) }
        }
        KEYBOARD => fields.take::<(Vec<i32>, bool, bool)>().map(drop),
        SCENE => fields.take::<(String, Vec<(String, String)>)>().map(drop),
        _ => None,
    }
}

/// The identifier of a scene, and where it begins in its settings.
fn find_scene(settings: &[u8]) -> Option<(usize, String)> {
    let mut fields = Fields::new(settings.to_vec());
    let (kind, _group, _title) = fields.take::<(i16, String, String)>()?;
    let begins = settings.len() - fields.rest().len();
    (kind == SCENE).then(|| fields.take()).flatten().map(|name| (begins, name))
}

pub fn scene(settings: &[u8]) -> Option<String> {
    find_scene(settings).map(|(_, name)| name)
}

/// The settings of a scene with another identifier.
pub fn renamed(settings: &[u8], name: &str) -> Option<Vec<u8>> {
    let (begins, _) = find_scene(settings)?;
    // As long as it says, because a letter that cannot be read is longer once it is a text.
    let old = u16::from_be_bytes([*settings.get(begins)?, *settings.get(begins + 1)?]);
    let (before, after) = (&settings[..begins], settings.get(begins + 2 + usize::from(old)..)?);
    let length = u16::try_from(name.len()).ok()?;
    Some([before, &length.to_be_bytes(), name.as_bytes(), after].concat())
}

/// Other identifiers to try when the one of a scene is taken: `intro_2`, `intro_3`...
pub fn others(name: &str) -> impl Iterator<Item = String> {
    (2..).map(move |number| {
        let end = format!("_{number}");
        let begin: String = name.chars().take(MOST_LETTERS - end.len()).collect();
        begin + &end
    })
}

/// What a wired waits for, when some scenes have another identifier now. It is written as `cutscene.intro.1`, with tabs between them.
pub fn follow_scenes(class: &str, config: &str, scenes: &HashMap<String, String>) -> String {
    if class != WAITS_FOR_AN_ANSWER || scenes.is_empty() {
        return config.to_owned();
    }
    let follow = |input: &str| {
        let (scene, choice) = input.strip_prefix("cutscene.")?.split_once('.')?;
        Some(format!("cutscene.{}.{choice}", scenes.get(scene)?))
    };
    config.split('\t').map(|input| follow(input).unwrap_or_else(|| input.to_owned())).collect::<Vec<_>>().join("\t")
}

/// The furni of a window and its settings, as they travel after its number.
pub fn read(mut fields: Fields) -> Option<(i32, Vec<u8>)> {
    let id = fields.take()?;
    let mut settings = fields.rest().to_vec();
    pass(&mut fields)?;
    settings.truncate(settings.len() - fields.rest().len());
    Some((id, settings))
}

pub fn are_whole(settings: &[u8]) -> bool {
    let mut fields = Fields::new(settings.to_vec());
    pass(&mut fields).is_some() && fields.rest().is_empty()
}

pub fn save(id: i32, settings: &[u8]) {
    Packets.send(Outgoing::WiredUiSaveConfiguration, &[&id.to_be_bytes(), settings].concat());
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn text(text: &str) -> Vec<u8> {
        [(text.len() as u16).to_be_bytes().as_slice(), text.as_bytes()].concat()
    }

    fn of(kind: i16, parts: &[&[u8]]) -> Vec<u8> {
        [&kind.to_be_bytes(), text("group").as_slice(), &text("¿Qué título?"), &parts.concat()].concat()
    }

    /// One of each kind, with the choices of a scene first.
    pub fn all() -> [Vec<u8>; 6] {
        let (one, two) = (1i32.to_be_bytes(), 2i32.to_be_bytes());
        [
            of(SCENE, &[&text("scene"), &two, &text(""), &text("Sí, ¡vamos!"), &text("no"), &text("No")]),
            of(NOTIFICATION, &[&text("body"), &text("ok")]),
            of(WARNING, &[&text("body"), &text("ok"), &[0]]),
            of(WARNING, &[&text("body"), &text("ok"), &[1], &text("cancel")]),
            of(CONFIRMATION, &[&text("body"), &text("yes"), &text("no")]),
            of(KEYBOARD, &[&one, &two, &[1, 0]]),
        ]
    }

    #[test]
    fn a_scene_takes_another_identifier_and_the_wired_that_wait_for_it_follow() {
        let [settings, notification, ..] = all();
        assert_eq!((scene(&settings).as_deref(), scene(&notification)), (Some("scene"), None));
        let other = renamed(&settings, "scene_2").unwrap();
        assert!(are_whole(&other) && scene(&other).as_deref() == Some("scene_2"));
        assert_eq!(renamed(&other, "scene"), Some(settings));
        assert_eq!(others("scene").take(2).collect::<Vec<_>>(), ["scene_2", "scene_3"]);
        assert!(others(&"a".repeat(MOST_LETTERS)).take(200).all(|name| name.len() == MOST_LETTERS));

        let scenes = HashMap::from([("scene".to_owned(), "scene_2".to_owned()), ("scene_2".to_owned(), "scene_3".to_owned())]);
        let config = "cutscene.scene.1\tcutscene.scene_2.no\tcutscene.other.1\tkeyboard.key_q";
        let followed = "cutscene.scene_2.1\tcutscene.scene_3.no\tcutscene.other.1\tkeyboard.key_q";
        assert_eq!(follow_scenes(WAITS_FOR_AN_ANSWER, config, &scenes), followed);
        assert_eq!(follow_scenes("wf_trg_says_something", config, &scenes), config);
    }

    #[test]
    fn the_settings_of_each_window_are_taken_whole_and_nothing_else() {
        for settings in all() {
            assert!(are_whole(&settings));
            let message = [&7i32.to_be_bytes(), settings.as_slice(), &[9, 9]].concat();
            assert_eq!(read(Fields::new(message)), Some((7, settings.clone())));
            for cut in 0..settings.len() {
                assert!(!are_whole(&settings[..cut]), "{cut} of {settings:?}");
            }
        }
        assert!(!are_whole(&of(4, &[])), "a window that is not known");
    }

    #[test]
    fn a_scene_that_cannot_be_read_well_is_renamed_too() {
        let short = |text: &[u8]| [&(text.len() as u16).to_be_bytes(), text].concat();
        let settings = [SCENE.to_be_bytes().to_vec(), short(b""), short(b""), short(&[0xff, 0xfe, 0xff])].concat();
        let new = renamed(&settings, "intro").unwrap();
        assert_eq!(scene(&new).as_deref(), Some("intro"));
    }
}
