use plugins::api::Plugins;
use plugins::prelude::*;

use crate::CARD_BG;

const TOOLS: [(&str, &str); 3] = [
    (
        "floor-editor",
        "Change the floor and the door in the room's floor editor",
    ),
    (
        "wired-reference",
        "Look up Wired classes, options and limits in the Wired Club catalog",
    ),
    (
        "plugin-shop",
        "Search the plugin shop for a plugin that can do something else",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Tool,
    Plugin,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Mention {
    slug: String,
    detail: String,
    group: Group,
}

impl Mention {
    fn label(&self) -> String {
        format!("@{}", self.slug)
    }
}

pub fn pick(ui: &mut Ui, query: &str) -> Option<String> {
    let mentions = matching(query);
    let mut picked = None;
    ui.boxed(|ui| {
        ui.text("Mention a plugin or tool").bold();
        if mentions.is_empty() {
            ui.text("No matching plugins or tools").small();
            return;
        }
        let groups = [Group::Tool, Group::Plugin]
            .into_iter()
            .filter(|group| mentions.iter().any(|mention| mention.group == *group))
            .count() as u32;
        let height = (mentions.len() as u32 * 42 + groups * 20 + 8).clamp(70, 360);
        ui.list(height, |ui| {
            for (group, heading) in [(Group::Tool, "Internal tools"), (Group::Plugin, "Plugins")] {
                let mut first = true;
                for mention in mentions.iter().filter(|mention| mention.group == group) {
                    if first {
                        ui.text(heading).small();
                        first = false;
                    }
                    if ui
                        .item(mention.label(), |_| {})
                        .detail(&mention.detail)
                        .clicked()
                    {
                        picked = Some(mention.slug.clone());
                    }
                }
            }
        });
    })
    .width(360)
    .padding(8)
    .color(CARD_BG);
    picked
}

pub fn active_token(prompt: &str) -> Option<(usize, String)> {
    if prompt.is_empty() || prompt.chars().last().is_some_and(char::is_whitespace) {
        return None;
    }
    let start = prompt
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_whitespace())
        .map_or(0, |(at, ch)| at + ch.len_utf8());
    let rest = prompt[start..].strip_prefix('@')?;
    if rest
        .chars()
        .all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_'))
    {
        Some((start, rest.to_lowercase()))
    } else {
        None
    }
}

pub fn apply(prompt: &mut String, start: Option<usize>, slug: &str) {
    if let Some(start) = start.filter(|start| *start <= prompt.len()) {
        prompt.replace_range(start.., &format!("@{slug} "));
        return;
    }
    if !prompt.is_empty() && !prompt.chars().last().is_some_and(char::is_whitespace) {
        prompt.push(' ');
    }
    prompt.push('@');
    prompt.push_str(slug);
    prompt.push(' ');
}

fn matching(query: &str) -> Vec<Mention> {
    let query = query.trim().trim_start_matches('@').to_lowercase();
    let mut found: Vec<Mention> = TOOLS
        .iter()
        .map(|(slug, detail)| Mention {
            slug: (*slug).to_owned(),
            detail: (*detail).to_owned(),
            group: Group::Tool,
        })
        .collect();
    let mut seen: Vec<String> = Vec::new();
    let plugins = Plugins.search("");
    for offer in plugins.offers.into_iter().filter(|offer| offer.installed) {
        if offer.id == "agent" {
            continue;
        }
        let slug = slugify(&offer.name);
        let slug = if slug.is_empty() { slugify(&offer.id) } else { slug };
        if slug.is_empty() || seen.contains(&slug) {
            continue;
        }
        seen.push(slug.clone());
        found.push(Mention { slug, detail: offer.description, group: Group::Plugin });
    }
    for action in plugins.actions {
        if action.plugin == "agent" {
            continue;
        }
        let slug = slugify(&action.plugin_name);
        let slug = if slug.is_empty() { slugify(&action.plugin) } else { slug };
        if slug.is_empty() || seen.contains(&slug) {
            continue;
        }
        seen.push(slug.clone());
        found.push(Mention { slug, detail: action.help, group: Group::Plugin });
    }
    if query.is_empty() {
        return found;
    }
    found.retain(|mention| {
        mention.slug.contains(&query)
            || mention.detail.to_lowercase().contains(&query)
            || mention.label().to_lowercase().contains(&query)
    });
    found
}

fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in text.chars().flat_map(char::to_lowercase) {
        let mapped = match ch {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            ch if ch.is_ascii_alphanumeric() => ch,
            _ => ' ',
        };
        if mapped == ' ' {
            pending_dash = !out.is_empty();
        } else {
            if pending_dash {
                out.push('-');
                pending_dash = false;
            }
            out.push(mapped);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_localized_plugin_name_becomes_a_mention_slug() {
        assert_eq!(slugify("Precio de furnis"), "precio-de-furnis");
        assert_eq!(slugify("  Ezbuilder  "), "ezbuilder");
        assert_eq!(slugify("Diseño y niñez"), "diseno-y-ninez");
    }

    #[test]
    fn an_active_mention_is_found_at_the_end_of_the_message() {
        assert_eq!(active_token("hola @pre"), Some((5, "pre".to_owned())));
        assert_eq!(
            active_token("@floor-editor"),
            Some((0, "floor-editor".to_owned()))
        );
        assert_eq!(active_token("hola @pre "), None);
        assert_eq!(active_token("correo@example"), None);
        assert_eq!(active_token("hola @pre, mira"), None);
    }

    #[test]
    fn picking_a_mention_replaces_the_token_or_is_added_to_the_message() {
        let mut prompt = "hola @pre".to_owned();
        let start = active_token(&prompt).map(|(start, _)| start);
        apply(&mut prompt, start, "precio-de-furnis");
        assert_eq!(prompt, "hola @precio-de-furnis ");
        let mut prompt = "hola".to_owned();
        apply(&mut prompt, None, "floor-editor");
        assert_eq!(prompt, "hola @floor-editor ");
        let mut prompt = String::new();
        apply(&mut prompt, None, "floor-editor");
        assert_eq!(prompt, "@floor-editor ");
    }
}
