use super::*;
use crate::clip::{Loader, Saver, Step};
use crate::tape::{Player, Tape};

const LONG: u32 = 900_000;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as i32
    }
}

fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::default();
    write(&mut w);
    w.done()
}

fn furni(w: &mut Writer, id: i32, dice: &mut Dice) {
    w.ints(&[id, 1 + id % 7, dice.roll(20), dice.roll(20), 2 * dice.roll(4)]).text("0.0").text("1.0").int(0);
    match id % 3 {
        0 => w.int(0).text(&dice.roll(4).to_string()),
        1 => w.int(MAP_DATA).int(1).text("state").text(&dice.roll(4).to_string()),
        _ => w.int(NUMBER_DATA).int(2).int(dice.roll(9)).int(3),
    };
    w.ints(&[-1, 1, 500 + id % 4]);
}

const MAP_DATA: i32 = 1;
const NUMBER_DATA: i32 = 5;

fn person(w: &mut Writer, index: i32, dice: &mut Dice) {
    w.int(9000 + index).text(&format!("Walker{index}")).text("").text("hr-100-61").ints(&[index, dice.roll(20), dice.roll(20)]).text("0.0");
    w.ints(&[2, 1]).text("M").ints(&[-1, 0]).text("").text("").int(0).flag(false).text("").text("").int(0).ints(&[0, 0]);
}

fn entered(room: i32, dice: &mut Dice) -> Vec<Message> {
    let many = 40;
    vec![
        (Incoming::RoomReady, body(|w| _ = w.text("model_a").int(room))),
        (Incoming::RoomProperty, body(|w| _ = w.text("wallpaper").text("201"))),
        (Incoming::HeightMap, body(|w| _ = w.int(20).int(400).raw(&[0; 800]))),
        (Incoming::FloorHeightMap, body(|w| _ = w.flag(true).int(-1).text("0000").int(0))),
        (
            Incoming::Objects,
            body(|w| {
                w.int(4);
                (0..4).for_each(|owner| _ = w.int(500 + owner).text(&format!("Owner{owner}")));
                w.int(many);
                (1..=many).for_each(|id| furni(w, id, dice));
            }),
        ),
        (
            Incoming::Users,
            body(|w| {
                w.int(6);
                (1..=6).for_each(|index| person(w, index, dice));
            }),
        ),
    ]
}

fn happening(dice: &mut Dice) -> Message {
    let (id, index) = (1 + dice.roll(60), 1 + dice.roll(9));
    match dice.roll(22) {
        0 => (
            Incoming::ObjectAdd,
            body(|w| {
                furni(w, id, dice);
                w.text(&format!("Owner{}", id % 4));
            }),
        ),
        1 => (Incoming::ObjectUpdate, body(|w| furni(w, id, dice))),
        2 => (Incoming::ObjectRemove, body(|w| _ = w.text(&id.to_string()).flag(false).int(1).int(0))),
        3 => (Incoming::ObjectDataUpdate, body(|w| _ = w.text(&id.to_string()).int(0).text("2"))),
        4 => (Incoming::DiceValue, body(|w| _ = w.int(id).int(dice.roll(7)))),
        5 => (Incoming::SlideObjectBundle, body(|w| _ = w.ints(&[1, 2, 3, 4, 1, id]).text("0.0").text("1.5").int(0))),
        6 => (
            Incoming::Users,
            body(|w| {
                w.int(1);
                person(w, index, dice);
            }),
        ),
        7 => (Incoming::UserRemove, leaving(index)),
        8..=10 => {
            let (x, y) = (dice.roll(20), dice.roll(20));
            let words = ["/flatctrl 4/mv 3,4,0.0//", "/sit 1.0//", "//"][dice.roll(3) as usize];
            (Incoming::UserUpdate, body(|w| _ = w.int(1).ints(&[index, x, y]).text("0.0").ints(&[2, 2, 0]).text(words).int(0)))
        }
        11 => (Incoming::Dance, body(|w| _ = w.int(index).int(dice.roll(3)))),
        12 => (Incoming::AvatarEffect, body(|w| _ = w.int(index).int(dice.roll(3)).int(0))),
        13 => (Incoming::Sleep, body(|w| _ = w.int(index).flag(dice.roll(2) == 1))),
        14 => (Incoming::UserChange, body(|w| _ = w.int(index).text("hd-180-1").text("M").text("hi").int(0))),
        15 => (Incoming::AreaHide, body(|w| _ = w.int(id).flag(dice.roll(2) == 1).ints(&[1, 1, 2, 2]).flag(false))),
        16 => (Incoming::WiredFurniTransparency, body(|w| _ = w.int(1).int(id).int(50 * dice.roll(2)).flag(false).int(500))),
        17 => (Incoming::WiredUserHighlight, body(|w| _ = w.int(1).int(index).ints(&[dice.roll(2), 0, 0, 0, 300]))),
        18 => (Incoming::HeightMapUpdate, body(|w| _ = w.raw(&[1, dice.roll(20) as u8, dice.roll(20) as u8]).short(256))),
        19 => (Incoming::FurniRecolorUpdate, body(|w| _ = w.int(1).int(1).int(id).short(1).short(2).short(3))),
        20 => (
            Incoming::ItemAdd,
            body(|w| _ = w.text(&(id % 8).to_string()).int(4).text(":w=1,2 l=3,4 l").text("1").ints(&[-1, 0, 502]).text("Owner2")),
        ),
        _ => (Incoming::ItemRemove, body(|w| _ = w.text(&(id % 8).to_string()).int(1))),
    }
}

fn filled(room: i32, dice: &mut Dice) -> Scene {
    let mut scene = Scene::default();
    for (name, body) in entered(room, dice) {
        scene.apply(name, &body).unwrap();
    }
    scene
}

#[track_caller]
fn assert_becomes(from: &Scene, to: &Scene, why: &str) {
    let mut shown = from.clone();
    for (name, body) in from.turned_into(to) {
        assert!(body.len() < 16 << 10, "{} is too long: {}", name.name(), body.len());
        shown.apply(name, &body).unwrap_or_else(|| panic!("{} cannot be read", name.name()));
    }
    (shown.owners, shown.ready) = (to.owners.clone(), to.ready.clone());
    assert!(shown == *to, "{why}: {}", different(&shown, to));
}

#[test]
fn any_moment_can_become_any_other() {
    for seed in 1..40 {
        let dice = &mut Dice(seed * 7919);
        let mut scene = filled(77, dice);
        let mut moments = vec![scene.clone()];
        for step in 0..400 {
            let (name, body) = happening(dice);
            scene.apply(name, &body).unwrap_or_else(|| panic!("{} cannot be read", name.name()));
            if step % 40 == 0 {
                moments.push(scene.clone());
            }
        }
        for (a, from) in moments.iter().enumerate() {
            for (b, to) in moments.iter().enumerate() {
                assert_becomes(from, to, &format!("seed {seed}: from {a} to {b}"));
            }
            assert!(from.turned_into(from).is_empty());
        }
    }
}

#[test]
fn another_room_is_built_from_nothing() {
    let dice = &mut Dice(11);
    let (here, there) = (filled(1, dice), filled(2, dice));
    assert_eq!(here.turned_into(&there)[0].0, Incoming::RoomReady);
    assert_becomes(&here, &there, "another room");
}

fn arrive(player: &mut Player, shown: &mut Scene) {
    while player.is_on_the_way() {
        for (name, body) in player.come_closer().into_iter().flatten() {
            shown.apply(name, &body).unwrap();
        }
    }
}

#[test]
fn what_is_played_ends_as_what_was_recorded() {
    for seed in 1..20 {
        let dice = &mut Dice(seed * 104_729);
        let mut live = filled(5, dice);
        let mut tape = Tape::default();
        tape.start(0, &live);
        tape.start(2_000, &live);
        assert!(tape.is_on());
        let mut now = 2_000;
        for _ in 0..600 {
            now += dice.roll(120) as u32;
            let (name, body) = happening(dice);
            tape.follow(&mut live, now, name, &body, LONG).unwrap();
        }
        let mut player = tape.recorded(now, &live).unwrap();
        let mut shown = Scene::default();
        arrive(&mut player, &mut shown);
        while !player.is_over() {
            for (name, body) in player.go_on(50.0, 3) {
                shown.apply(name, &body).unwrap();
            }
            let mut seen = shown.clone();
            seen.owners = player.shown.owners.clone();
            assert!(seen == player.shown, "seed {seed}, at {}", player.at);
        }
        assert!(player.shown == live, "seed {seed}: the end");
        let middle = f64::from(player.from + (player.to - player.from) / 2);
        player.aim(middle);
        arrive(&mut player, &mut shown);
        shown.owners = player.shown.owners.clone();
        assert!(shown == player.shown, "seed {seed}: the jump");
    }
}

fn kept(player: Player) -> Vec<u8> {
    let mut saver = Saver::new(player);
    (0..1_000).find_map(|_| saver.go_on()).expect("it ends")
}

fn loaded(file: Vec<u8>, here: &Scene) -> Option<Player> {
    let mut loader = Loader::new(file, here)?;
    (0..1_000).find_map(|_| match loader.go_on() {
        Step::More => None,
        Step::Done(player) => Some(Some(*player)),
        Step::Broken => Some(None),
    })?
}

#[test]
fn a_kept_clip_shows_the_same_as_the_tape() {
    for seed in 1..12 {
        let dice = &mut Dice(seed * 15_485_863);
        let mut live = filled(5, dice);
        let mut tape = Tape::default();
        tape.begin(1_000, &live);
        let mut now = 1_000;
        for _ in 0..900 {
            now += dice.roll(90) as u32;
            let (name, body) = happening(dice);
            tape.follow(&mut live, now, name, &body, LONG).unwrap();
        }
        let start = 1_000 + dice.roll(20_000) as u32;
        let mut first = tape.recorded(now, &live).unwrap().starting(start);
        let file = kept(first.clone());
        let mut second = loaded(file.clone(), &Scene::default()).expect("a good file");
        assert_eq!(second.to - second.from, now - start);
        for part in 0..=20 {
            let after = f64::from(now - start) * f64::from(part) / 20.0;
            first.aim(f64::from(start) + after);
            second.aim(after);
            let (mut one, mut two) = (Scene::default(), Scene::default());
            (first, second) = (first.over(Scene::default()), second.over(Scene::default()));
            arrive(&mut first, &mut one);
            arrive(&mut second, &mut two);
            two.owners = one.owners.clone();
            assert!(one == two, "seed {seed}, part {part}: {}", different(&one, &two));
        }
        for _ in 0..200 {
            let mut spoiled = file.clone();
            let at = dice.roll(spoiled.len() as i32) as usize;
            spoiled[at] ^= 1 + dice.roll(255) as u8;
            spoiled.truncate(spoiled.len() - dice.roll(3) as usize);
            _ = loaded(spoiled, &Scene::default());
        }
    }
}

#[test]
fn a_great_room_travels_in_parts() {
    let mut to = Scene::default();
    to.apply(Incoming::RoomReady, &body(|w| _ = w.text("model_a").int(3))).unwrap();
    let dice = &mut Dice(3);
    for first in (0..10_000).step_by(200) {
        let some = body(|w| {
            w.int(4);
            (0..4).for_each(|owner| _ = w.int(500 + owner).text(&format!("Owner{owner}")));
            w.int(200);
            (first..first + 200).for_each(|id| furni(w, id, dice));
        });
        to.apply(Incoming::Objects, &some).unwrap();
    }
    let messages = Scene::default().turned_into(&to);
    assert!(messages.len() < 60, "{}", messages.len());
    assert_becomes(&Scene::default(), &to, "ten thousand furni");
}

fn different(a: &Scene, b: &Scene) -> String {
    let same = [
        ("walls", (&a.properties, &a.heights, &a.plan, &a.shape, &a.areas) == (&b.properties, &b.heights, &b.plan, &b.shape, &b.areas)),
        ("floor", a.floor == b.floor),
        ("wall", a.wall == b.wall),
        ("units", a.units == b.units),
        ("labels", a.labels == b.labels),
        ("veils", a.veils == b.veils),
        ("glows", a.glows == b.glows),
        ("fx", a.gauges == b.gauges && a.levels == b.levels),
    ];
    same.iter().filter(|(_, is_same)| !is_same).map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
}
