use plugins::testing::Client;

use super::*;

const ROOM: i32 = 77;

fn body(write: impl FnOnce(&mut Writer)) -> Vec<u8> {
    let mut w = Writer::default();
    write(&mut w);
    w.done()
}

fn person(index: i32, name: &str) -> Vec<u8> {
    body(|w| {
        w.int(1).int(9000 + index).text(name).text("").text("hr-100-61").ints(&[index, 3, 4]).text("0.0");
        w.ints(&[2, 1]).text("M").ints(&[-1, 0]).text("").text("").int(0).flag(false).text("").text("").int(0).ints(&[0, 0]);
    })
}

fn line(index: i32, words: &str) -> Vec<u8> {
    body(|w| _ = w.int(index).text(words).ints(&[0, 0, 0, 0]))
}

fn arrives(client: &mut Client<Recorder>, name: Incoming, body: Vec<u8>) -> bool {
    client.happens(PacketIn::new(name, body)).is_cancelled()
}

fn in_a_room() -> Client<Recorder> {
    in_a_room_with(Recorder::default())
}

fn in_a_room_with(plugin: Recorder) -> Client<Recorder> {
    let mut client = Client::with(plugin);
    for (name, body) in [
        (Incoming::RoomReady, body(|w| _ = w.text("model_a").int(ROOM))),
        (Incoming::HeightMap, body(|w| _ = w.int(2).int(4).raw(&[0; 8]))),
        (Incoming::FloorHeightMap, body(|w| _ = w.flag(true).int(-1).text("00\r00").int(0))),
        (Incoming::Users, person(1, "Alma")),
    ] {
        assert!(!arrives(&mut client, name, body));
    }
    client.wait(Duration::from_secs(5));
    client
}

fn delivered(client: &Client<Recorder>) -> Vec<Message> {
    let read = |call: &String| {
        let (name, bytes) = call.strip_prefix("Packets.simulate(")?.strip_suffix("])")?.split_once(", [")?;
        let name = Incoming::ALL.iter().copied().find(|known| known.name() == name)?;
        Some((name, bytes.split(", ").filter(|byte| !byte.is_empty()).map(|byte| byte.parse().unwrap()).collect()))
    };
    client.done().iter().filter_map(read).collect()
}

fn count(client: &Client<Recorder>, start: &str) -> usize {
    client.done().iter().filter(|call| call.starts_with(start)).count()
}

fn follow(mirror: &mut Scene, client: &mut Client<Recorder>) -> Vec<Incoming> {
    let all = delivered(client);
    client.forget();
    for (name, body) in &all {
        mirror.apply(*name, body).unwrap();
    }
    all.into_iter().map(|(name, _)| name).collect()
}

#[test]
fn the_live_room_is_held_back_and_comes_back_up_to_date() {
    let mut client = in_a_room();
    assert!(!arrives(&mut client, Incoming::Users, person(2, "Pip")));
    client.wait(Duration::from_secs(5));
    let mut mirror = client.plugin().live.clone();
    client.command("replay 8");
    client.wait(Duration::from_millis(100));
    follow(&mut mirror, &mut client);
    assert_eq!(mirror.units.len(), 1, "Pip had not come yet");
    assert!(arrives(&mut client, Incoming::Users, person(3, "Lou")));
    assert!(arrives(&mut client, Incoming::UserRemove, body(|w| _ = w.text("1"))));
    assert!(arrives(&mut client, Incoming::Chat, line(2, "hello")));
    client.wait(Duration::from_secs(4));
    follow(&mut mirror, &mut client);
    assert_eq!(mirror.units.len(), 2, "Pip has come in the replay, Lou only in the live room");
    client.open(Recorder::BAR).click("Live");
    client.wait(Duration::from_millis(200));
    let names = follow(&mut mirror, &mut client);
    assert_eq!(mirror.units.keys().copied().collect::<Vec<_>>(), [2, 3]);
    assert_eq!(names[names.len() - 2..], [Incoming::YouAreNotSpectator, Incoming::Chat]);
    assert!(!arrives(&mut client, Incoming::Chat, line(2, "again")));
}

#[test]
fn nothing_is_sent_to_the_hotel_while_watching() {
    let mut client = in_a_room();
    client.command("replay");
    let blocked = allowed::held_back().count();
    assert!(blocked > 400 && blocked == count(&client, "Packets.block("));
    for name in [Outgoing::MoveAvatar, Outgoing::Chat, Outgoing::UseFurniture, Outgoing::StartTyping, Outgoing::ClickFurni] {
        assert!(client.did(|| name.block()), "{name:?}");
    }
    assert!(!client.did(|| Outgoing::OpenFlatConnection.block()));
    client.wait(Duration::from_secs(1));
    client.open(Recorder::BAR).click("Live");
    assert_eq!(blocked, count(&client, "Packets.unblock("));
}

#[test]
fn going_elsewhere_ends_the_replay() {
    let mut client = in_a_room();
    client.command("replay");
    client.wait(Duration::from_secs(1));
    client.forget();
    client.happens(PacketOut::new(Outgoing::OpenFlatConnection, body(|w| _ = w.int(5).text("").int(0))));
    assert_eq!(count(&client, "Packets.unblock("), allowed::held_back().count());
    assert!(client.plugin().player.is_none());
    assert!(!arrives(&mut client, Incoming::RoomReady, body(|w| _ = w.text("model_b").int(5))));
    client.wait(Duration::from_secs(3));
    assert!(!client.plugin().tape.is_on());
}

#[test]
fn a_room_that_ends_by_itself_ends_the_replay() {
    let mut client = in_a_room();
    client.command("replay");
    client.wait(Duration::from_secs(1));
    assert!(!arrives(&mut client, Incoming::CloseConnection, Vec::new()));
    assert!(client.plugin().player.is_none() && !client.plugin().tape.is_on());
}

#[test]
fn a_real_spectator_stays_one() {
    let mut client = in_a_room();
    assert!(!arrives(&mut client, Incoming::YouAreSpectator, number(ROOM)));
    client.command("replay");
    client.wait(Duration::from_secs(1));
    client.open(Recorder::BAR).click("Live");
    client.wait(Duration::from_secs(1));
    assert!(delivered(&client).iter().all(|(name, _)| *name != Incoming::YouAreNotSpectator));
}

#[test]
fn the_end_waits_for_the_player() {
    let mut client = in_a_room();
    client.command("replay 2");
    client.wait(Duration::from_secs(1));
    assert!(!client.plugin().is_paused);
    client.wait(Duration::from_secs(3));
    assert!(client.plugin().is_paused && client.plugin().player.as_ref().unwrap().is_over());
}

#[test]
fn a_crowd_never_sends_more_than_the_client_takes() {
    let mut client = in_a_room();
    for second in 0..20 {
        for index in 2..60 {
            let dance = second % 2;
            if second == 0 {
                arrives(&mut client, Incoming::Users, person(index, "Walker"));
            }
            arrives(&mut client, Incoming::Dance, body(|w| _ = w.int(index).int(dance)));
        }
        client.wait(Duration::from_secs(1));
    }
    client.command("replay");
    let mut most = 0;
    for _ in 0..300 {
        client.forget();
        client.wait(Duration::from_millis(100));
        most = most.max(delivered(&client).len());
    }
    assert!(most <= AT_ONCE as usize + 10, "{most}");
    assert!(client.plugin().player.as_ref().unwrap().is_over());
}

fn with_a_clip() -> Client<Recorder> {
    let mut client = in_a_room();
    arrives(&mut client, Incoming::Users, person(2, "Pip"));
    arrives(&mut client, Incoming::Chat, line(2, "hello"));
    client.wait(Duration::from_secs(6));
    client.command("keep 8");
    client.wait(Duration::from_secs(2));
    assert_eq!(client.plugin().clips.len(), 1);
    client
}

fn only_clip(client: &Client<Recorder>) -> Clip {
    client.plugin().clips[0].clone()
}

fn play_clip(client: &mut Client<Recorder>) {
    let name = only_clip(client).name;
    client.open(Recorder::PANEL).tab("My clips (1)").click(&name);
    client.wait(Duration::from_millis(500));
}

#[test]
fn a_kept_clip_is_played_over_the_room_where_the_player_is() {
    let mut client = with_a_clip();
    let clip = only_clip(&client);
    assert!(clip.length == 8_000 && clip.bytes > 0, "{clip:?}");
    for (name, body) in [
        (Incoming::CloseConnection, Vec::new()),
        (Incoming::RoomReady, body(|w| _ = w.text("model_b").int(5))),
        (Incoming::HeightMap, body(|w| _ = w.int(2).int(4).raw(&[1; 8]))),
        (Incoming::FloorHeightMap, body(|w| _ = w.flag(true).int(-1).text("11\r11").int(0))),
        (Incoming::Users, person(7, "Zoe")),
    ] {
        assert!(!arrives(&mut client, name, body));
    }
    client.wait(Duration::from_secs(3));
    let live = client.plugin().live.clone();
    let mut mirror = live.clone();
    client.forget();
    play_clip(&mut client);
    let names = follow(&mut mirror, &mut client);
    assert!(!names.contains(&Incoming::RoomReady), "the room stays the one of the hotel: {names:?}");
    assert_eq!((mirror.room, mirror.units.keys().copied().collect::<Vec<_>>()), (5, vec![1]));
    assert!(client.plugin().watched == Some(clip.id));
    client.wait(Duration::from_secs(8));
    let names = follow(&mut mirror, &mut client);
    assert!(names.contains(&Incoming::Chat) && mirror.units.len() == 2);
    client.open(Recorder::BAR).click("Live");
    client.wait(Duration::from_secs(1));
    follow(&mut mirror, &mut client);
    assert!(mirror == live && client.plugin().watched.is_none());
}

#[test]
fn a_kept_clip_is_played_from_the_hotel_view() {
    let mut client = with_a_clip();
    arrives(&mut client, Incoming::CloseConnection, Vec::new());
    let mut mirror = Scene::default();
    client.restart();
    client.forget();
    play_clip(&mut client);
    let names = follow(&mut mirror, &mut client);
    assert_eq!(names[..2], [Incoming::YouAreSpectator, Incoming::RoomReady]);
    assert_eq!((mirror.room, mirror.units.len()), (ROOM, 1));
    client.open(Recorder::BAR).click("Live");
    client.wait(Duration::from_secs(1));
    assert!(follow(&mut mirror, &mut client).contains(&Incoming::CloseConnection));
}

#[test]
fn a_clip_goes_from_the_replay_to_the_shelf() {
    let mut client = in_a_room();
    client.wait(Duration::from_secs(20));
    client.command("replay 10");
    client.wait(Duration::from_secs(1));
    client.open(Recorder::PANEL).click("Keep this clip");
    client.wait(Duration::from_secs(2));
    assert_eq!(only_clip(&client).length, 10_000);
    assert!(client.plugin().player.is_some());
    play_clip(&mut client);
    assert_eq!(client.plugin().watched, Some(1));
    client.open(Recorder::PANEL).tab("Replay").click("Back to live");
    assert!(client.plugin().player.is_none());
}

#[test]
fn a_clip_is_only_played_in_its_hotel() {
    let mut client = with_a_clip();
    client.when(|| Hotel.name(), Some(HotelName::Es));
    play_clip(&mut client);
    assert!(client.plugin().player.is_none() && client.plugin().job.is_none());
    assert!(client.open(Recorder::PANEL).shows("Kept in another hotel"));
    client.when(|| Hotel.name(), Some(HotelName::Com));
    play_clip(&mut client);
    assert!(client.plugin().player.is_some());
}

#[test]
fn a_spoiled_clip_is_said_to_be_one() {
    let mut client = with_a_clip();
    let file = only_clip(&client).file();
    for spoiled in [Some(vec![1, 2, 3]), Some(b"ROOMREC1\0\0\0\x09\0\0\0\x01abc".to_vec()), None] {
        client.when(|| Storage.read_bytes(&file), spoiled);
        play_clip(&mut client);
        assert!(client.plugin().player.is_none() && client.plugin().job.is_none());
        assert!(client.open(Recorder::PANEL).shows("can no longer be read"));
    }
}

#[test]
fn a_full_shelf_keeps_nothing_more() {
    let full = Clip { id: 4, name: "Full".into(), bytes: 8 << 20, ..Clip::default() };
    let mut client = in_a_room_with(Recorder { clips: vec![full], ..Recorder::default() });
    client.command("keep 3");
    client.wait(Duration::from_secs(2));
    assert!(client.plugin().clips.len() == 1 && client.plugin().job.is_none());
    assert!(client.open(Recorder::PANEL).shows("no space left"));
}
