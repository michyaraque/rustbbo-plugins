use plugins::testing::Client;

use super::*;

fn client() -> Client<Toolbox> {
    Client::with(Toolbox::default())
}

fn count_calls(client: &Client<Toolbox>, call: &str) -> usize {
    client
        .done()
        .iter()
        .filter(|done| done.as_str() == call)
        .count()
}

fn enable_autoclick_capture(client: &mut Client<Toolbox>) {
    client.open(AutoClick::WINDOW).toggle("Capture room clicks");
}

#[test]
fn at_first_it_changes_nothing() {
    let mut client = client();
    client.enters("Pip");
    assert!(!client.walk((4, 5)).is_cancelled());
    let line = client.says("Pip", "@red@hello");
    assert_eq!(
        (line.text.as_str(), line.only_history),
        ("@red@hello", false)
    );
    let mut window = client.open(Toolbox::PANEL);
    assert!(
        window
            .tab("General")
            .shows("Nothing: everything is as always.")
    );
}

#[test]
fn showfps_and_showstats_toggle_the_performance_panel() {
    let mut client = client();
    client.when(|| ClientSetting::PerformancePanel.is_on(), false);
    client.command("showfps");
    assert_eq!(
        count_calls(&client, "Client.set(PerformancePanel, true)"),
        1
    );

    client.when(|| ClientSetting::PerformancePanel.is_on(), true);
    client.command("showstats");
    assert_eq!(
        count_calls(&client, "Client.set(PerformancePanel, false)"),
        1
    );

    client.when(|| ClientSetting::PerformancePanel.is_on(), false);
    client.command("showstats");
    assert_eq!(
        count_calls(&client, "Client.set(PerformancePanel, true)"),
        2
    );
}

#[test]
fn whisper_accepts_a_bracketed_room_user_name_or_id() {
    let mut client = client();
    let target = client.is_here("Lilith");
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper [Lilith] hello world");
    assert!(client.did(|| Chat.whisper("Lilith", "hello world")));

    client.command(&format!("whisper [{}] hello by ID", target.id));
    assert!(client.did(|| Chat.whisper("Lilith", "hello by ID")));
}

#[test]
fn whisper_treats_a_bracketed_value_without_a_following_message_as_text() {
    let mut client = client();
    client.is_here("hello");
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper [hello world]");
    assert!(client.did(|| Chat.whisper("Pip", "hello world")));

    client.command("whisper [hello]");
    assert!(client.did(|| Chat.whisper("Pip", "hello")));
}

#[test]
fn autoclick_captures_furni_in_order_and_marks_them() {
    let mut client = client();
    let first = client.room_has("chair");
    let second = client.room_has("table");

    client.command("autoclick");
    assert!(!client.click(&first).is_cancelled());
    client.open(AutoClick::WINDOW).toggle("Capture room clicks");

    assert!(client.walk((6, 7)).is_cancelled());
    assert!(client.click(&first).is_cancelled());
    assert!(client.click(&second).is_cancelled());
    assert!(client.click(&first).is_cancelled());
    assert!(client.draws("1"));
    assert!(!client.draws("2"));

    client.open(AutoClick::WINDOW).toggle("Capture room clicks");
    assert!(!client.walk((6, 7)).is_cancelled());
}

#[test]
fn autoclick_start_and_stop_keep_the_window_open() {
    let mut client = client();
    let furni = client.room_has("chair");
    let other_furni = client.room_has("table");

    client.command("autoclick");
    let mut window = client.open(AutoClick::WINDOW);
    window.toggle("Capture room clicks");
    drop(window);
    client.click(&furni);
    client.open(AutoClick::WINDOW).click("Start");
    assert!(client.is_open(AutoClick::WINDOW));

    client.open(AutoClick::WINDOW).click("Stop");

    assert!(client.is_open(AutoClick::WINDOW));
    assert!(!client.click(&other_furni).is_cancelled());
    assert!(!client.draws("2"));
}

#[test]
fn autoclick_command_stops_a_repeat_without_clearing_its_sequence() {
    let mut client = client();
    let mut furni = client.room_has("chair");
    let tile = furni.tile.expect("room furni has a tile");
    furni.class.can_walk = true;
    client.furni_moves(furni.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&furni);

    let mut window = client.open(AutoClick::WINDOW);
    window.click("Start");
    drop(window);
    assert!(client.is_open(AutoClick::WINDOW));
    assert!(client.did(|| Me.walk(tile)));

    client.command("autoclick");
    assert!(client.is_open(AutoClick::WINDOW));
    assert!(client.draws("1"));
    let walks = client
        .done()
        .iter()
        .filter(|done| done.as_str().starts_with("Me.walk("))
        .count();
    client.wait(Duration::from_millis(1100));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count(),
        walks
    );
}

#[test]
fn autoclick_use_waits_until_within_one_tile_even_for_walkable_furni() {
    let mut client = client();
    let mut first = client.room_has("chair");
    first.class.can_walk = true;
    first.class.can_sit = true;
    first.class.can_lie = true;
    client.furni_moves(first.clone());
    let mut second = client.room_has("table");
    second.tile = Some((5, 5).into());
    second.class.can_walk = false;
    second.class.can_sit = false;
    second.class.can_lie = false;
    client.furni_moves(second.clone());
    let first_tile = first.tile.expect("room furni has a tile");
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&first);
    client.click(&second);
    let mut window = client.open(AutoClick::WINDOW);
    let first_row = if first.class.name.is_empty() {
        format!("Furni {}", first.id.number)
    } else {
        format!("{} ({})", first.class.name, first.id.number)
    };
    window.row(&first_row).pick("Action", "Use");
    window.number("Delay between actions (ms)", 100);
    window.toggle("Repeat the sequence");
    window.click("Start");
    drop(window);

    assert!(client.is_open(AutoClick::WINDOW));
    assert!(client.did(|| first.use_it()));
    let walks = client
        .done()
        .iter()
        .filter(|done| done.as_str().starts_with("Me.walk("))
        .count();

    client.walks("Me", (first_tile.x, first_tile.y + 2));
    client.wait(Duration::from_millis(210));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count(),
        walks
    );

    client.walks("Me", (first_tile.x, first_tile.y + 1));
    client.wait(Duration::from_millis(90));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.wait(Duration::from_millis(20));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count(),
        walks
    );
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        2
    );
}

#[test]
fn autoclick_auto_uses_furni_without_can_walk_and_repeats_by_default() {
    let mut client = client();
    let mut furni = client.room_has("chair");
    let tile = furni.tile.expect("room furni has a tile");
    furni.class.can_walk = false;
    furni.class.can_sit = false;
    furni.class.can_lie = false;
    client.furni_moves(furni.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&furni);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 200);
    window.click("Start");
    drop(window);
    assert!(client.is_open(AutoClick::WINDOW));
    assert!(client.did(|| furni.use_it()));
    assert!(!client.did(|| Me.walk(tile)));

    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.walks("Me", (tile.x, tile.y + 1));
    client.wait(Duration::from_millis(180));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.wait(Duration::from_millis(20));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        2
    );
}

#[test]
fn autoclick_repeat_uses_each_item_once_per_interval() {
    let mut client = client();
    let mut first = client.room_has("chair");
    first.class.can_walk = false;
    first.class.can_sit = false;
    first.class.can_lie = false;
    client.furni_moves(first.clone());
    let mut second = client.room_has("table");
    second.class.can_walk = false;
    second.class.can_sit = false;
    second.class.can_lie = false;
    client.furni_moves(second.clone());

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&first);
    client.click(&second);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 200);
    window.toggle("Wait for the user to reach each furni before the next action");
    window.click("Start");

    let first_call = format!(
        "Furniture.use_it(FurniId {{ number: {}, on_wall: false }})",
        first.id.number
    );
    let second_call = format!(
        "Furniture.use_it(FurniId {{ number: {}, on_wall: false }})",
        second.id.number
    );
    assert_eq!(count_calls(&client, &first_call), 1);
    assert_eq!(count_calls(&client, &second_call), 0);

    client.wait(Duration::from_millis(180));
    assert_eq!(count_calls(&client, &first_call), 1);
    assert_eq!(count_calls(&client, &second_call), 0);
    client.wait(Duration::from_millis(20));
    assert_eq!(count_calls(&client, &first_call), 1);
    assert_eq!(count_calls(&client, &second_call), 1);

    client.wait(Duration::from_millis(180));
    assert_eq!(count_calls(&client, &first_call), 1);
    assert_eq!(count_calls(&client, &second_call), 1);
    client.wait(Duration::from_millis(20));
    assert_eq!(count_calls(&client, &first_call), 2);
    assert_eq!(count_calls(&client, &second_call), 1);
}

#[test]
fn autoclick_auto_walks_when_furni_can_be_sat_or_lay_on() {
    let mut client = client();
    let mut chair = client.room_has("chair");
    chair.class.can_sit = true;
    chair.class.can_walk = false;
    let chair_tile = chair.tile.expect("room furni has a tile");
    client.furni_moves(chair.clone());

    let mut bed = client.room_has("bed");
    bed.tile = Some((5, 5).into());
    bed.class.can_lie = true;
    bed.class.can_walk = false;
    client.furni_moves(bed.clone());
    client.walks("Me", (8, 8));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&chair);
    client.click(&bed);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 200);
    window.click("Start");

    let walks = client
        .done()
        .iter()
        .filter(|done| done.as_str().starts_with("Me.walk("))
        .count();
    assert_eq!(walks, 1);
    assert!(
        !client
            .done()
            .iter()
            .any(|done| done.as_str().starts_with("Furniture.use_it("))
    );

    client.walks("Me", (8, 9));
    client.wait(Duration::from_millis(210));
    assert!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count()
            >= walks + 2
    );
    assert!(!client.did(|| chair.use_it()));

    client.walks("Me", chair_tile);
    client.wait(Duration::from_millis(210));
    assert!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count()
            >= walks + 3
    );
    assert!(!client.did(|| chair.use_it()));
    assert!(!client.did(|| bed.use_it()));
}

#[test]
fn autoclick_walks_to_an_open_tile_within_a_large_furnis_footprint() {
    let mut client = client();
    let mut chair = client.room_has("chair");
    chair.tile = Some((5, 5).into());
    chair.class.width = 2;
    chair.class.length = 1;
    chair.class.can_sit = true;
    client.furni_moves(chair.clone());
    let mut bed = client.room_has("bed");
    bed.tile = Some((8, 8).into());
    bed.class.can_lie = true;
    client.furni_moves(bed.clone());
    client.walks("Me", (10, 10));
    client.when(
        || Room.way(Tile { x: 10, y: 10 }, Tile { x: 5, y: 5 }),
        Vec::<Tile>::new(),
    );

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&chair);
    client.click(&bed);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 200);
    window.click("Start");

    assert!(client.did(|| Me.walk((6, 5))));
    assert!(!client.did(|| Me.walk((5, 4))));

    client.walks("Me", (5, 4));
    client.wait(Duration::from_millis(210));
    assert!(!client.did(|| Me.walk((8, 8))));

    client.walks("Me", (5, 5));
    client.wait(Duration::from_millis(210));
    assert!(client.did(|| Me.walk((8, 8))));
}

#[test]
fn autoclick_waits_on_an_occupied_footprint_when_arrival_wait_is_enabled() {
    let mut client = client();
    let mut chair = client.room_has("chair");
    chair.tile = Some((5, 5).into());
    chair.class.width = 1;
    chair.class.length = 1;
    chair.class.can_sit = true;
    client.furni_moves(chair.clone());
    let mut table = client.room_has("table");
    table.class.can_walk = false;
    table.class.can_sit = false;
    table.class.can_lie = false;
    client.furni_moves(table.clone());
    client.walks("Me", (10, 10));
    client.when(
        || Room.way(Tile { x: 10, y: 10 }, Tile { x: 5, y: 5 }),
        Vec::<Tile>::new(),
    );

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&chair);
    client.click(&table);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 100);
    window.toggle("Repeat the sequence");
    window.click("Start");
    drop(window);
    client.wait(Duration::from_millis(210));

    assert!(!client.did(|| Me.walk((5, 5))));
    assert!(!client.did(|| chair.use_it()));
    assert!(!client.did(|| table.use_it()));

    client.when(
        || Room.way(Tile { x: 10, y: 10 }, Tile { x: 5, y: 5 }),
        vec![Tile { x: 5, y: 5 }],
    );
    client.wait(Duration::from_millis(210));
    assert!(client.did(|| Me.walk((5, 5))));
    assert!(!client.did(|| chair.use_it()));

    client.walks("Me", (5, 5));
    client.wait(Duration::from_millis(210));
    assert!(!client.did(|| chair.use_it()));
}

#[test]
fn autoclick_retries_walk_when_arrived_outside_the_furni() {
    let mut client = client();
    let mut chair = client.room_has("chair");
    chair.tile = Some((5, 5).into());
    chair.class.can_walk = true;
    client.furni_moves(chair.clone());
    client.walks("Me", (10, 10));
    client.when(
        || Room.way(Tile { x: 10, y: 10 }, Tile { x: 5, y: 5 }),
        vec![Tile { x: 5, y: 5 }],
    );

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&chair);
    let mut window = client.open(AutoClick::WINDOW);
    window
        .number("Delay between actions (ms)", 100)
        .click("Start");
    drop(window);

    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count(),
        1
    );

    client.wait(Duration::from_millis(210));

    assert!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count()
            >= 2
    );

    client.walks("Me", (10, 10));
    assert!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count()
            >= 2
    );
}

#[test]
fn autoclick_auto_uses_one_way_doors_even_when_can_walk_is_true() {
    let mut client = client();
    let mut door = client.room_has("one_way_door");
    door.tile = Some((7, 8).into());
    let tile = door.tile.expect("door has a tile");
    door.class.code = "one_way_door*5".to_owned();
    door.direction = Direction::East;
    door.class.can_walk = true;
    client.furni_moves(door.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&door);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 100);
    window.number("Delay between one-way gates (ms)", 100);
    window.toggle("Repeat the sequence");
    window.click("Start");
    drop(window);

    let approach = door.direction.from(tile);
    assert!(client.did(|| Me.walk(approach)));
    assert!(!client.did(|| door.use_it()));
    client.walks("Me", approach);
    assert!(client.did(|| door.use_it()));
    assert!(!client.did(|| Me.walk(tile)));
    assert!(!client.did(|| Me.look_at(tile)));
}

#[test]
fn autoclick_continues_to_next_furni_after_using_one_way_door_with_arrival_wait() {
    let mut client = client();
    let mut door = client.room_has("one_way_door");
    door.tile = Some((7, 8).into());
    door.direction = Direction::East;
    door.class.code = "one_way_door*5".to_owned();
    client.furni_moves(door.clone());
    let approach = door.direction.from(door.tile.expect("door has a tile"));
    let mut chair = client.room_has("chair");
    chair.tile = Some((4, 4).into());
    chair.class.can_walk = true;
    client.furni_moves(chair.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&door);
    client.click(&chair);
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 100);
    window.number("Delay between one-way gates (ms)", 200);
    window.toggle("Repeat the sequence");
    window.click("Start");
    drop(window);

    assert!(client.did(|| Me.walk(approach)));
    assert!(!client.did(|| door.use_it()));
    client.walks("Me", approach);
    assert!(client.did(|| door.use_it()));
    assert!(!client.did(|| Me.walk((4, 4))));
    client.wait(Duration::from_millis(190));
    assert!(!client.did(|| Me.walk((4, 4))));
    client.wait(Duration::from_millis(20));
    assert!(client.did(|| Me.walk((4, 4))));
    assert!(!client.did(|| chair.use_it()));
}

#[test]
fn autoclick_consecutive_one_way_doors_advance_by_delay_without_arrival() {
    let mut client = client();
    let mut first = client.room_has("one_way_door");
    first.tile = Some((5, 5).into());
    first.class.code = "one_way_door*2".to_owned();
    client.furni_moves(first.clone());
    let mut second = client.room_has("one_way_door");
    second.tile = Some((8, 8).into());
    second.class.code = "one_way_door*5".to_owned();
    client.furni_moves(second.clone());
    let mut third = client.room_has("one_way_door");
    third.tile = Some((11, 11).into());
    third.class.code = "one_way_door*8".to_owned();
    client.furni_moves(third.clone());
    let mut table = client.room_has("table");
    table.tile = Some((2, 2).into());
    table.class.can_walk = false;
    table.class.can_sit = false;
    table.class.can_lie = false;
    client.furni_moves(table.clone());
    client.walks("Me", (6, 5));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    for furni in [&first, &second, &third, &table] {
        client.click(furni);
    }
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 200);
    window.number("Delay between one-way gates (ms)", 200);
    window.toggle("Repeat the sequence");
    window.click("Start");
    drop(window);

    let first_approach = first
        .direction
        .from(first.tile.expect("first door has a tile"));
    assert!(client.did(|| Me.walk(first_approach)));
    assert!(!client.did(|| first.use_it()));
    client.wait(Duration::from_millis(210));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Me.walk("))
            .count(),
        1
    );
    client.walks("Me", first_approach);
    assert!(client.did(|| first.use_it()));
    assert!(!client.did(|| Me.look_at(first.tile.expect("first door has a tile"))));
    assert!(!client.did(|| second.use_it()));
    assert!(!client.did(|| {
        Me.walk(
            second
                .direction
                .from(second.tile.expect("second door has a tile")),
        )
    }));

    client.wait(Duration::from_millis(180));
    assert!(!client.did(|| second.use_it()));
    client.wait(Duration::from_millis(20));
    assert!(client.did(|| second.use_it()));
    assert!(!client.did(|| third.use_it()));
    assert!(!client.did(|| {
        Me.walk(
            third
                .direction
                .from(third.tile.expect("third door has a tile")),
        )
    }));

    client.wait(Duration::from_millis(180));
    assert!(!client.did(|| third.use_it()));
    client.wait(Duration::from_millis(20));
    assert!(client.did(|| third.use_it()));
    assert!(!client.did(|| table.use_it()));

    client.wait(Duration::from_millis(180));
    assert!(!client.did(|| table.use_it()));
    client.wait(Duration::from_millis(20));
    assert!(client.did(|| table.use_it()));
}

#[test]
fn autoclick_approaches_a_new_one_way_group_after_a_walk_action() {
    let mut client = client();
    let mut first = client.room_has("one_way_door");
    first.tile = Some((4, 4).into());
    first.direction = Direction::East;
    first.class.code = "one_way_door*2".to_owned();
    client.furni_moves(first.clone());

    let mut roller = client.room_has("roller");
    roller.tile = Some((6, 6).into());
    roller.class.can_walk = true;
    client.furni_moves(roller.clone());

    let mut second = client.room_has("one_way_door");
    second.tile = Some((9, 9).into());
    second.direction = Direction::East;
    second.class.code = "one_way_door*5".to_owned();
    client.furni_moves(second.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    for furni in [&first, &roller, &second] {
        client.click(furni);
    }
    let mut window = client.open(AutoClick::WINDOW);
    window.number("Delay between actions (ms)", 200);
    window.number("Delay between one-way gates (ms)", 200);
    window.click("Start");
    drop(window);

    let first_approach = first
        .direction
        .from(first.tile.expect("first gate has a tile"));
    assert!(client.did(|| Me.walk(first_approach)));
    client.walks("Me", first_approach);
    assert!(client.did(|| first.use_it()));

    client.wait(Duration::from_millis(210));
    assert!(client.did(|| Me.walk(roller.tile.expect("roller has a tile"))));
    client.walks("Me", roller.tile.expect("roller has a tile"));
    client.wait(Duration::from_millis(210));

    let second_approach = second
        .direction
        .from(second.tile.expect("second gate has a tile"));
    assert!(client.did(|| Me.walk(second_approach)));
    assert!(!client.did(|| second.use_it()));
    client.walks("Me", second_approach);
    assert!(client.did(|| second.use_it()));
}

#[test]
fn autoclick_general_delay_defaults_to_250_ms() {
    let mut client = client();
    let mut chair = client.room_has("chair");
    chair.tile = Some((5, 5).into());
    chair.class.can_walk = false;
    chair.class.can_sit = false;
    chair.class.can_lie = false;
    client.furni_moves(chair.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&chair);
    client.open(AutoClick::WINDOW).click("Start");

    assert!(client.did(|| chair.use_it()));
    client.wait(Duration::from_millis(260));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.walks("Me", (5, 5));
    client.wait(Duration::from_millis(239));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.wait(Duration::from_millis(20));
    assert!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count()
            >= 2
    );
}

#[test]
fn autoclick_one_way_delay_defaults_to_500_ms() {
    let mut client = client();
    let mut door = client.room_has("one_way_door");
    door.tile = Some((5, 5).into());
    door.class.code = "one_way_door*5".to_owned();
    client.furni_moves(door.clone());
    let approach = door.direction.from(door.tile.expect("door has a tile"));
    client.walks("Me", approach);

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&door);
    let mut window = client.open(AutoClick::WINDOW);
    window.click("Start");
    drop(window);

    assert!(client.did(|| door.use_it()));
    client.wait(Duration::from_millis(480));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.wait(Duration::from_millis(40));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        2
    );
}

#[test]
fn autoclick_delay_is_at_least_100_ms() {
    let mut client = client();
    let mut chair = client.room_has("chair");
    chair.tile = Some((5, 5).into());
    chair.class.can_walk = false;
    chair.class.can_sit = false;
    chair.class.can_lie = false;
    client.furni_moves(chair.clone());
    client.walks("Me", (10, 10));

    client.command("autoclick");
    enable_autoclick_capture(&mut client);
    client.click(&chair);
    let mut window = client.open(AutoClick::WINDOW);
    window
        .number("Delay between actions (ms)", 0)
        .click("Start");
    drop(window);

    assert!(client.did(|| chair.use_it()));
    client.wait(Duration::from_millis(110));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.walks("Me", (5, 5));
    client.wait(Duration::from_millis(89));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
    client.wait(Duration::from_millis(20));
    assert!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count()
            >= 2
    );
}

#[test]
fn whisper_uses_the_selected_user_when_the_first_word_is_not_a_room_user() {
    let mut client = client();
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper hello world");

    assert!(client.did(|| Chat.whisper("Pip", "hello world")));
}

#[test]
fn whisper_does_not_treat_an_unbracketed_room_user_name_as_a_recipient() {
    let mut client = client();
    client.is_here("Lilith");
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper Lilith hello world");

    assert!(client.did(|| Chat.whisper("Pip", "Lilith hello world")));
}

#[test]
fn whisper_uses_the_selected_user_for_an_unbracketed_account_id() {
    let mut client = client();
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper 393943284 hello world");

    assert!(client.did(|| Chat.whisper("Pip", "393943284 hello world")));
}

#[test]
fn whisper_reports_a_missing_bracketed_user() {
    let mut client = client();
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper [Missing] hello world");

    assert!(client.did(|| Chat.notice("No user was found to whisper to")));
}

#[test]
fn whisper_reports_a_missing_bracketed_account_id() {
    let mut client = client();
    client.is_here("Pip");
    client.click("Pip");

    client.command("whisper [393943284] hello world");

    assert!(client.did(|| Chat.notice("No user was found to whisper to")));
}

#[test]
fn whisper_completes_a_room_user_name_in_the_chat_box() {
    let mut client = client();
    client.is_here("Lilith");
    client.when(|| Chat.commands(), Vec::new());

    client.happens(Written {
        text: ":whisper Lilith ".to_owned(),
    });

    assert_eq!(client.written(), ":whisper [Lilith] ");
}

#[test]
fn whisper_keeps_the_bracketed_recipient_prompt_after_enter() {
    let mut client = client();
    let target = client.is_here("Lilith");
    client.when(|| Chat.commands(), Vec::new());
    client.happens(Written {
        text: ":whisper [Lilith] ".to_owned(),
    });

    client.command("whisper [Lilith]");

    assert!(!client.did(|| Chat.whisper("Lilith", "")));
    assert!(client.did(|| Chat.write(&format!(":whisper [{}] ", target.name))));
    assert_eq!(client.written(), ":whisper [Lilith] ");
}

#[test]
fn whisper_restores_the_recipient_prompt_after_sending_a_message() {
    let mut client = client();
    let target = client.is_here("Lilith");
    client.when(|| Chat.commands(), Vec::new());
    client.happens(Written {
        text: ":whisper [Lilith] hello".to_owned(),
    });

    client.command("whisper [Lilith] hello");

    assert!(client.did(|| Chat.whisper("Lilith", "hello")));
    assert!(client.did(|| Chat.write(&format!(":whisper [{}] ", target.name))));
    assert_eq!(client.written(), ":whisper [Lilith] ");
}

#[test]
fn custom_window_header_and_bar_colors_are_active_by_default() {
    let client = client();
    let (window, bar) = seasons::colors(Clock.today())
        .unwrap_or((Color::rgb(193, 50, 112), Color::rgb(117, 30, 75)));
    let header = seasons::header_color(Clock.today()).unwrap_or(Color::rgb(117, 30, 75));
    assert!(client.did(|| Theme.window_color(Some(window))));
    assert!(client.did(|| Theme.header_color(Some(header))));
    assert!(client.did(|| Theme.bar_color(Some(bar))));
    assert!(client.did(|| Theme.bar_opacity(50)));
}

#[test]
fn reopening_tools_restores_custom_colors_after_the_season_ends() {
    let mut client = client();
    client.when(
        || Clock.now(),
        Date {
            year: 2026,
            month: 10,
            day: 4,
            weekday: Weekday::Sunday,
            hour: 12,
            minute: 0,
            second: 0,
        },
    );
    {
        let _window = client.open(Toolbox::PANEL);
    }
    assert!(client.did(|| Theme.window_color(Some(Color::rgb(0xF0, 0x5D, 0x1A)))));
    assert!(client.did(|| Theme.bar_color(Some(Color::rgb(0x64, 0x01, 0x82)))));

    client.when(
        || Clock.now(),
        Date {
            year: 2026,
            month: 11,
            day: 4,
            weekday: Weekday::Wednesday,
            hour: 12,
            minute: 0,
            second: 0,
        },
    );
    {
        let _window = client.open(Toolbox::PANEL);
    }
    assert!(client.did(|| Theme.window_color(Some(Color::rgb(193, 50, 112)))));
    assert!(client.did(|| Theme.bar_color(Some(Color::rgb(117, 30, 75)))));
}

#[test]
fn seasonal_colors_refresh_without_opening_tools() {
    let mut client = client();
    client.when(
        || Clock.now(),
        Date {
            year: 2026,
            month: 10,
            day: 4,
            weekday: Weekday::Sunday,
            hour: 12,
            minute: 0,
            second: 0,
        },
    );
    {
        let _window = client.open(Toolbox::PANEL);
    }
    assert!(client.did(|| Theme.window_color(Some(Color::rgb(0xF0, 0x5D, 0x1A)))));
    client.close(Toolbox::PANEL);

    client.when(
        || Clock.now(),
        Date {
            year: 2026,
            month: 11,
            day: 4,
            weekday: Weekday::Wednesday,
            hour: 12,
            minute: 0,
            second: 0,
        },
    );
    client.wait(Duration::from_secs(60));

    assert!(client.did(|| Theme.window_color(Some(Color::rgb(193, 50, 112)))));
}

#[test]
fn seasonal_landing_variables_refresh_without_opening_tools() {
    let mut client = client();
    client.when(
        || Clock.now(),
        Date {
            year: 2099,
            month: 10,
            day: 4,
            weekday: Weekday::Sunday,
            hour: 12,
            minute: 0,
            second: 0,
        },
    );
    client.wait(Duration::from_secs(60));
    for &(name, value) in seasons::variables(seasons::LandingSeason::Halloween) {
        assert!(client.did(|| Hotel.set_external_variable(name, value)));
    }

    client.when(
        || Clock.now(),
        Date {
            year: 2099,
            month: 11,
            day: 4,
            weekday: Weekday::Wednesday,
            hour: 12,
            minute: 0,
            second: 0,
        },
    );
    client.wait(Duration::from_secs(60));
    for name in seasons::LANDING_VARIABLE_NAMES {
        assert!(client.did(|| Hotel.reset_external_variable(name)));
    }
}

#[test]
fn official_design_hides_custom_controls_and_restores_the_clients_theme() {
    let mut client = client();
    client.command("seasonal");
    client.command("wincolor #123456");
    client.command("headercolor #234567");
    client.command("barcolor #345678");
    let mut window = client.open(Toolbox::PANEL);
    let client_tab = window.tab("Client");
    assert!(client_tab.shows("Official design"));
    assert!(client_tab.shows("Colours of the season"));

    client_tab.toggle("Official design");
    let client_tab = window.tab("Client");
    assert!(client_tab.shows("Official design"));
    assert!(!client_tab.shows("Colours of the season"));
    assert!(!client_tab.shows("Another colour for the windows"));
    assert!(!client_tab.shows("Transparency of the windows"));
    assert!(!client_tab.shows("Another colour for the header"));
    assert!(!client_tab.shows("Hex colour for the bottom bar"));
    assert!(!client_tab.shows("Transparency of the bottom bar"));
    drop(window);
    assert!(client.did(|| Theme.window_color(None)));
    assert!(client.did(|| Theme.header_color(None)));
    assert!(client.did(|| Theme.window_opacity(100)));
    assert!(client.did(|| Theme.bar_color(None)));
    assert!(client.did(|| Theme.bar_opacity(100)));

    let mut window = client.open(Toolbox::PANEL);
    let client_tab = window.tab("Client");
    client_tab.toggle("Official design");
    assert!(client_tab.shows("Colours of the season"));
    drop(window);
    assert!(client.did(|| Theme.window_color(Some(Color::rgb(0x12, 0x34, 0x56)))));
    assert!(client.did(|| Theme.header_color(Some(Color::rgb(0x23, 0x45, 0x67)))));
    assert!(client.did(|| Theme.bar_color(Some(Color::rgb(0x34, 0x56, 0x78)))));
}

#[test]
fn seasonal_colors_hide_only_custom_color_controls() {
    let mut client = client();
    let seasonal_active = seasons::colors(Clock.today()).is_some();
    let mut window = client.open(Toolbox::PANEL);
    let tab = window.tab("Client");
    assert!(tab.is_on("Colours of the season"));
    assert!(tab.is_enabled("Colours of the season"));
    let mut section = tab.row("Windows and bottom bar");
    for label in [
        "Another colour for the windows",
        "Hex colour for the windows",
        "Another colour for the header",
        "Hex colour for the header",
        "Another colour for the bottom bar",
        "Hex colour for the bottom bar",
    ] {
        assert_eq!(section.shows(label), !seasonal_active, "{label}");
        if !seasonal_active {
            assert!(section.is_enabled(label), "{label}");
        }
    }
    for label in [
        "Transparency of the windows",
        "Transparency of the bottom bar",
    ] {
        assert!(section.shows(label));
    }
    if seasonal_active {
        section.toggle("Colours of the season");
        assert!(section.is_enabled("Another colour for the windows"));
    }
}

#[test]
fn hiding_parts_of_the_room_does_not_depend_on_the_official_design() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    assert!(!window.tab("Client").shows("Hide the information panel"));
    assert!(
        !window
            .tab("Client")
            .shows("Hide the mark of those you ignore")
    );
    window.tab("Client").toggle("Official design");

    let room = window.tab("Room");
    assert!(room.shows("Hide the information panel"));
    assert!(room.shows("Hide the mark of those you ignore"));
    room.toggle("Hide the information panel")
        .toggle("Hide the mark of those you ignore");
    drop(window);
    assert!(client.did(|| Theme.hide(ScreenPart::Information)));
    assert!(client.did(|| Theme.hide(ScreenPart::IgnoredMark)));
}

#[test]
fn seasonal_reception_variables_are_applied_or_restored_on_startup() {
    let client = client();
    if let Some(season) = seasons::for_day(Clock.today()) {
        for &(name, value) in seasons::variables(season) {
            assert!(client.did(|| Hotel.set_external_variable(name, value)));
        }
    } else {
        for name in seasons::LANDING_VARIABLE_NAMES {
            assert!(!client.did(|| Hotel.reset_external_variable(name)));
        }
    }
}

#[test]
fn avatar_and_ghost_furni_controls_are_in_actions() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    assert!(window.tab("Actions").shows("Your avatar, as you see it"));
    assert!(window.tab("Actions").shows("A furni that only you see"));
    assert!(!window.tab("Client").shows("Your avatar, as you see it"));
    assert!(!window.tab("Room").shows("A furni that only you see"));
    assert!(window.tab("Actions").shows("Search effects"));
    assert!(window.tab("Actions").shows("Search item"));
}

#[test]
fn spoofed_furni_and_mpu_toggle_is_in_room_view() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    assert!(window.tab("Room").shows("The view"));
    assert!(window.tab("Room").shows("Hide advertisements"));
    assert!(window.tab("Room").shows("Centre the room"));
    assert!(window.tab("Room").shows("Spin the room"));
    assert!(window.tab("Room").shows("Show spoofed furni and MPUs"));
}

#[test]
fn afk_sends_activity_for_still_and_dancing_avatars_and_stops_when_disabled() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    assert!(window.tab("Actions").shows("Stay active while away"));
    drop(window);

    client.command("afkdebug");
    client.command("afk");
    client.wait(Duration::from_secs(60));
    assert!(client.did(|| Outgoing::AvatarExpression.send(0)));
    assert!(client.did(|| Chat.notice("[AfkDebug] Sent avatar expression 0")));

    client.dances("Me", Dance::Normal);
    client.wait(Duration::from_secs(60));
    assert!(client.did(|| Outgoing::MoveAvatar.send((12, 12))));
    assert!(client.did(|| Chat.notice("[AfkDebug] Moved avatar to 12, 12")));

    client.command("afk");
    let done = client.done();
    client.wait(Duration::from_secs(120));
    assert_eq!(client.done(), done);
}

#[test]
fn afk_is_off_by_default() {
    let mut client = client();
    client.enter_room("Another room");
    client.wait(Duration::from_secs(60));

    assert!(!client.did(|| Outgoing::AvatarExpression.send(0)));
    assert!(!client.did(|| Outgoing::MoveAvatar.send((12, 12))));
}

#[test]
fn room_scoped_toggles_reset_when_changing_rooms() {
    let mut client = client();
    client.enter_room("First room");
    client.command("walkblock");
    client.command("changes");
    assert!(client.walk((4, 5)).is_cancelled());

    client.enter_room("Second room");

    assert!(!client.walk((4, 5)).is_cancelled());
    let mut window = client.open(Toolbox::PANEL);
    assert!(!window.tab("General").shows("Do not walk"));
    assert!(!window.tab("General").shows("Keep the room as it is"));
}

#[test]
fn afk_debug_is_off_by_default_and_can_be_toggled() {
    let mut client = client();
    client.command("afk");
    let debug_notices = count_calls(
        &client,
        "Chat.notice(\"[AfkDebug] Sent avatar expression 0\")",
    );
    client.wait(Duration::from_secs(60));
    assert!(client.did(|| Outgoing::AvatarExpression.send(0)));
    assert_eq!(
        count_calls(
            &client,
            "Chat.notice(\"[AfkDebug] Sent avatar expression 0\")"
        ),
        debug_notices
    );

    client.command("afkdebug");
    client.wait(Duration::from_secs(60));
    assert!(client.did(|| Chat.notice("[AfkDebug] Sent avatar expression 0")));

    client.command("afkdebug");
    let debug_notices = count_calls(
        &client,
        "Chat.notice(\"[AfkDebug] Sent avatar expression 0\")",
    );
    client.wait(Duration::from_secs(60));
    assert_eq!(
        count_calls(
            &client,
            "Chat.notice(\"[AfkDebug] Sent avatar expression 0\")"
        ),
        debug_notices
    );
}

#[test]
fn afk_ui_toggle_starts_a_fresh_interval_after_entering_a_room() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Actions").toggle("Stay active while away");
    drop(window);

    client.wait(Duration::from_secs(30));
    client.enter_room("Another room");
    client.wait(Duration::from_secs(59));
    assert!(!client.did(|| Outgoing::AvatarExpression.send(0)));
    client.wait(Duration::from_secs(1));
    assert!(client.did(|| Outgoing::AvatarExpression.send(0)));
}

#[test]
fn what_is_changed_is_listed_and_can_be_undone() {
    let mut client = client();
    client.command("walkblock");
    client.command("afk");
    client.command("seasonal");
    client.command("changes");
    assert!(client.walk((4, 5)).is_cancelled());
    client.command("wincolor pink");
    assert!(client.did(|| Theme.window_color(Some(Color::PINK))));

    let mut window = client.open(Toolbox::PANEL);
    assert!(window.tab("General").shows("Colours of the season"));
    assert!(window.tab("General").shows("Do not walk"));
    assert!(window.tab("General").shows("Stay active while away"));
    assert!(window.tab("General").shows("Keep the room as it is"));
    window.row("Colours of the season").click("Undo");
    window.row("Another colour for the windows").click("Undo");
    window.row("Do not walk").click("Undo");
    window.row("Stay active while away").click("Undo");
    window.row("Keep the room as it is").click("Undo");
    assert!(window.shows("Nothing: everything is as always."));
    assert!(!client.walk((4, 5)).is_cancelled());
    let window = seasons::colors(Clock.today()).map_or(Color::rgb(193, 50, 112), |colors| colors.0);
    assert!(client.did(|| Theme.window_color(Some(window))));
}

#[test]
fn season_colors_override_custom_window_and_bar_colors_without_erasing_them() {
    let mut client = client();
    client.command("wincolor #123456");
    client.command("barcolor #654321");
    let seasonal = seasons::colors(Clock.today());
    let seasonal_header = seasons::header_color(Clock.today()).unwrap_or(Color::rgb(117, 30, 75));
    assert!(client.did(|| Theme.window_color(Some(
        seasonal.map_or(Color::rgb(0x12, 0x34, 0x56), |colors| colors.0)
    ))));
    assert!(client.did(|| Theme.bar_color(Some(
        seasonal.map_or(Color::rgb(0x65, 0x43, 0x21), |colors| colors.1)
    ))));
    assert!(client.did(|| Theme.header_color(Some(seasonal_header))));

    client.command("seasonal");
    assert!(client.did(|| Theme.window_color(Some(Color::rgb(0x12, 0x34, 0x56)))));
    assert!(client.did(|| Theme.bar_color(Some(Color::rgb(0x65, 0x43, 0x21)))));
    assert!(client.did(|| Theme.header_color(Some(Color::rgb(117, 30, 75)))));

    client.command("seasonal");
    assert!(client.did(|| Theme.window_color(Some(
        seasonal.map_or(Color::rgb(0x12, 0x34, 0x56), |colors| colors.0)
    ))));
    assert!(client.did(|| Theme.bar_color(Some(
        seasonal.map_or(Color::rgb(0x65, 0x43, 0x21), |colors| colors.1)
    ))));
    assert!(client.did(|| Theme.header_color(Some(seasonal_header))));
}

#[test]
fn what_was_on_is_done_again_when_the_client_opens() {
    let mut client = client();
    client.command("roomlight 40");
    client.command("fmutepets");
    client.forget();
    client.restart();
    assert!(client.did(|| Scenery.light(Color::WHITE, 40)));
    assert!(client.did(|| Chat.hide_bubbles_of(Speaker::Pet)));
}

#[test]
fn a_command_says_how_things_are_now() {
    let mut client = client();
    client.command("chatmute");
    assert!(client.did(|| Chat.notice("Silence the room: on")));
    client.command("chatmute");
    assert!(client.did(|| Chat.notice("Silence the room: off")));
}

#[test]
fn ctrl_and_shift_commands_toggle_their_click_options() {
    let mut client = client();
    client.command("ctrl");
    assert!(client.did(|| Chat.notice("Use the furni with Ctrl and a click: on")));
    client.command("ctrl");
    assert!(client.did(|| Chat.notice("Use the furni with Ctrl and a click: off")));

    client.command("shift");
    assert!(client.did(|| Chat.notice("Do not walk while Shift is held: on")));
    client.command("shift");
    assert!(client.did(|| Chat.notice("Do not walk while Shift is held: off")));
}

#[test]
fn playing_toggles_native_walk_behind_and_keeps_the_cursor_as_an_arrow() {
    let mut client = client();
    client.command("playing");
    assert_eq!(
        count_calls(&client, "Pointer.turn_on_walk_behind_users()"),
        1
    );
    client.drawn();
    assert!(client.did(|| Things::Users.cursor(Cursor::Arrow)));

    client.command("playing");
    assert_eq!(
        count_calls(&client, "Pointer.turn_off_walk_behind_users()"),
        1
    );
    client.drawn();
    assert!(client.did(|| Things::Users.cursor(Cursor::Usual)));
}

#[test]
fn pet_information_shows_id_and_position_in_its_infostand_panel() {
    let mut client = client();
    let pet = client.room_has_pet("Mochi");
    client.command("showinfo");
    assert!(
        client
            .open_on(Numbers::OF_PET, &pet)
            .shows(&format!("ID: {}", pet.id))
    );
    assert!(
        client
            .open_on(Numbers::OF_PET, &pet)
            .shows("Position (X, Y, Z): not available")
    );
}

#[test]
fn totem_command_cycles_use_pickup_and_replacement() {
    let mut client = client();
    let furni = client.room_has("lt_r26_totem3");
    let tile = furni.tile.expect("room furni has a tile");
    client.click(&furni);
    client.command("totem");

    client.wait(Duration::from_millis(500));
    assert!(client.did(|| furni.use_it()));
    client.wait(Duration::from_millis(500));
    assert!(client.did(|| furni.pick_up()));
    client.wait(Duration::from_millis(500));
    assert!(client.did(|| {
        Outgoing::PlaceObject.send(format!("-{} {} {} 0", furni.id.number, tile.x, tile.y))
    }));

    client.command("totem");
    client.wait(Duration::from_millis(500));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Furniture.use_it("))
            .count(),
        1
    );
}

#[test]
fn a_look_is_kept_with_a_command_and_worn_by_its_name() {
    let mut client = client();
    let look = Look::new("hd-180-1.ch-210-66", Gender::Female);
    client.is_here(User {
        name: "Pip".into(),
        look: look.clone(),
        ..User::default()
    });
    client.command("saveclone Pip");
    assert!(!client.did(|| Chat.notice("The look is in your wardrobe")));
    client.command("uselook pip");
    assert!(client.did(|| Me.wear(&look)));
}

#[test]
fn saving_a_look_has_a_short_save_button_and_no_success_notice() {
    let mut client = client();
    let look = Look::new("hd-180-1.ch-210-66", Gender::Female);
    client.is_here(User {
        name: "Pip".into(),
        look: look.clone(),
        ..User::default()
    });
    {
        let mut window = client.open(Toolbox::PANEL);
        let wardrobe = window.tab("Wardrobe");
        wardrobe.write("Name", "Party").click("Save");
        assert!(wardrobe.shows("Party"));
    }
    assert!(!client.did(|| Notifications.alert("HPlus", "The look is in your wardrobe")));
}

#[test]
fn sharing_a_saved_look_copies_its_name_after_figure_and_gender() {
    let mut client = client();
    let look = Look::new("hd-180-1.ch-210-66", Gender::Female);
    client.is_here(User {
        name: "Pip".into(),
        look,
        ..User::default()
    });
    client.command("saveclone Pip");
    client
        .open(Toolbox::PANEL)
        .tab("Wardrobe")
        .click("Copy to share it");
    assert!(client.did(|| Clipboard.write("hd-180-1.ch-210-66 F Pip")));
}

#[test]
fn devwar_opens_and_wears_a_body_garment() {
    let mut client = client();
    client.when(
        || Looks.garments(LookPart::Body, Gender::Male),
        vec![GarmentChoice {
            number: 1,
            colors: 0,
            needs_club: false,
            is_sold: false,
        }],
    );
    client.command("devwar");

    assert!(client.did(|| Toolbox::DEV_WARDROBE.open()));
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    window.wear(Garment {
        part: LookPart::Body,
        number: 1,
        colors: vec![],
    });
}

#[test]
fn devwar_highlights_the_gender_under_the_cursor() {
    let mut client = client();
    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    window.on_canvas("Choose avatar sex").click_figure(60);

    let before = window.on_canvas("Choose avatar sex").canvas();
    window
        .on_canvas("Choose avatar sex")
        .hover_canvas((170, 18));
    let after = window.on_canvas("Choose avatar sex").canvas();

    assert_ne!(before, after);
}

#[test]
fn devwar_highlights_the_save_button_under_the_cursor() {
    let mut client = client();
    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);

    let before = window.on_canvas("Save changes").canvas();
    window.on_canvas("Save changes").hover_canvas((68, 15));
    let after = window.on_canvas("Save changes").canvas();

    assert_ne!(before, after);
}

#[test]
fn devwar_opens_with_selected_look_then_remembers_last_saved_look() {
    let mut client = client();
    for gender in [Gender::Male, Gender::Female] {
        client.when(
            move || Looks.garments(LookPart::Body, gender),
            vec![GarmentChoice {
                number: 180,
                colors: 1,
                needs_club: false,
                is_sold: false,
            }],
        );
    }
    let selected_look = Look::new("hd-180-7.ch-210-66", Gender::Female);
    client.is_here(User {
        name: "Pip".into(),
        look: selected_look.clone(),
        ..User::default()
    });
    client.click("Pip");
    let me = Me.user().expect("the test avatar");

    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    assert!(window.shows("Pip"));
    window.on_canvas("Save changes").click_figure(1);
    drop(window);
    assert!(client.did(|| Incoming::UserChange.simulate((
        me.index,
        selected_look.figure.clone(),
        dev_wardrobe::gender_code(selected_look.gender),
        me.motto.clone(),
        me.achievement_points as i32,
    ))));

    client.enter_room("Another room");
    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    window.on_canvas("Save changes").click_figure(1);
    drop(window);
    assert!(client.did(|| Incoming::UserChange.simulate((
        me.index,
        selected_look.figure,
        dev_wardrobe::gender_code(Gender::Female),
        me.motto,
        me.achievement_points as i32,
    ))));
}

#[test]
fn devwar_without_a_selection_or_saved_look_uses_the_real_look() {
    let mut client = client();
    let me = Me.about().expect("the test avatar").look;
    let user = Me.user().expect("the test avatar");

    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    window.on_canvas("Save changes").click_figure(1);
    drop(window);
    assert!(client.did(|| Incoming::UserChange.simulate((
        user.index,
        me.figure,
        dev_wardrobe::gender_code(me.gender),
        user.motto,
        user.achievement_points as i32,
    ))));
}

#[test]
fn general_opens_developer_wardrobe() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window.tab("General").click("Open Developer Wardrobe");
    drop(window);

    assert!(client.did(|| Toolbox::DEV_WARDROBE.open()));
}

#[test]
fn general_opens_auto_click() {
    let mut client = client();
    client
        .open(Toolbox::PANEL)
        .tab("General")
        .click("Open AutoClick");

    assert!(client.is_open(AutoClick::WINDOW));
}

#[test]
fn devwar_save_applies_a_local_look_and_stop_restores_it() {
    let mut client = client();
    for gender in [Gender::Male, Gender::Female] {
        client.when(
            move || Looks.garments(LookPart::Body, gender),
            vec![GarmentChoice {
                number: 180,
                colors: 1,
                needs_club: false,
                is_sold: false,
            }],
        );
    }
    let original = Me.about().expect("the test avatar").look;
    let user = Me.user().expect("the test avatar");
    client.command("devwar");
    assert!(!client.draws("Developer Wardrobe active"));
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    let look = Look::new("hd-180-1", Gender::Female);
    window.wear(Garment {
        part: LookPart::Body,
        number: 180,
        colors: vec![1],
    });
    window.on_canvas("Choose avatar sex").click_figure(61);
    window.on_canvas("Save changes").click_figure(1);
    drop(window);

    assert!(client.draws("Developer Wardrobe active"));
    assert!(client.did(|| {
        Notifications.alert(
            Hotel.translate("Developer Wardrobe"),
            Hotel.translate(
                "Warning: Photos taken with clothes that are not yet for sale and/or that you have not purchased may result in sanctions. Use at your own risk.",
            ),
        )
    }));
    assert!(client.did(|| Incoming::UserChange.simulate((
        user.index,
        "hd-180-1".to_owned(),
        "F",
        user.motto.clone(),
        user.achievement_points as i32,
    ))));
    assert!(client.did(|| Toolbox::DEV_WARDROBE.close()));
    assert!(!client.did(|| Me.wear(&look)));
    assert!(!client.did(|| Looks.save(1, &look)));

    client.when(|| Me.user(), None::<User>);
    client.enter_room("Another room");
    client.wait(Duration::from_millis(500));
    client.when(|| Me.user(), Some(user.clone()));
    client.wait(Duration::from_millis(250));
    assert!(client.did(|| Incoming::UserChange.simulate((
        user.index,
        "hd-180-1".to_owned(),
        "F",
        user.motto.clone(),
        user.achievement_points as i32,
    ))));

    client.command("stopdevwar");
    assert!(!client.draws("Developer Wardrobe active"));
    let user = Me.user().expect("the test avatar");
    assert!(client.did(|| Incoming::UserChange.simulate((
        user.index,
        original.figure.clone(),
        dev_wardrobe::gender_code(original.gender),
        user.motto.clone(),
        user.achievement_points as i32,
    ))));

    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    window.wear(Garment {
        part: LookPart::Body,
        number: 180,
        colors: vec![1],
    });
    window.on_canvas("Choose avatar sex").click_figure(61);
    window.on_canvas("Save changes").click_figure(1);
    drop(window);
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|call| call
                .as_str()
                .starts_with("Notifications.alert(\"Developer Wardrobe\","))
            .count(),
        1
    );
}

#[test]
fn devwar_stops_spoofing_when_the_real_look_is_changed() {
    let mut client = client();
    for gender in [Gender::Male, Gender::Female] {
        client.when(
            move || Looks.garments(LookPart::Body, gender),
            vec![GarmentChoice {
                number: 180,
                colors: 1,
                needs_club: false,
                is_sold: false,
            }],
        );
    }
    let original = Me.about().expect("the test avatar").look;
    let user = Me.user().expect("the test avatar");
    client.command("devwar");
    let mut window = client.open(Toolbox::DEV_WARDROBE);
    window.wear(Garment {
        part: LookPart::Body,
        number: 180,
        colors: vec![1],
    });
    window.on_canvas("Choose avatar sex").click_figure(61);
    window.on_canvas("Save changes").click_figure(1);
    drop(window);

    client.happens(PacketOut::new(Outgoing::UpdateFigureData, Vec::new()));
    client.command("stopdevwar");
    assert!(!client.did(|| Incoming::UserChange.simulate((
        user.index,
        original.figure,
        dev_wardrobe::gender_code(original.gender),
        user.motto,
        user.achievement_points as i32,
    ))));
}

#[test]
fn wardrobe_offers_bulk_copy_and_paste_even_when_empty() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    let wardrobe = window.tab("Wardrobe");
    assert!(wardrobe.shows("Copy all looks"));
    assert!(wardrobe.shows("Paste look"));
    assert!(wardrobe.shows("Paste all looks"));
    assert!(wardrobe.shows("Clear all looks"));
}

#[test]
fn pasting_a_shared_look_adds_it_with_a_unique_generated_name() {
    let mut client = client();
    client.copies(
        "hr-515-40.hd-600-10.ch-665-1408.lg-3116-1408-1408.sh-735-1408.ha-3117-1408.fa-1205-1408 F",
    );
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Wardrobe").click("Paste look");
    assert!(window.tab("Wardrobe").shows("PastedLook1"));
    assert!(window.tab("Wardrobe").shows(
        "hr-515-40.hd-600-10.ch-665-1408.lg-3116-1408-1408.sh-735-1408.ha-3117-1408.fa-1205-1408"
    ));
    drop(window);
    assert!(client.did(|| Notifications.alert("HPlus", "The look is in your wardrobe")));
}

#[test]
fn pasted_look_name_in_clipboard_overrides_the_name_field() {
    let mut client = client();
    client.copies(
        "hr-515-40.hd-600-10.ch-665-1408.lg-3116-1408-1408.sh-735-1408.ha-3117-1408.fa-1205-1408 F Lilithcita de oro",
    );
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Wardrobe").click("Paste look");
    assert!(window.tab("Wardrobe").shows("Lilithcita de oro"));
}

#[test]
fn pasting_empty_or_unrelated_clipboard_text_does_not_add_a_look() {
    let mut client = client();
    client.copies("");
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Wardrobe").click("Paste look");
    assert!(window.tab("Wardrobe").shows("Nothing here yet."));
    drop(window);
    assert!(
        client.did(|| {
            Notifications.alert("HPlus", "The clipboard does not contain a valid look")
        })
    );

    client.copies("not a look");
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Wardrobe").click("Paste look");
    assert!(window.tab("Wardrobe").shows("Nothing here yet."));
}

#[test]
fn clearing_looks_from_the_wardrobe_button_removes_every_saved_look() {
    let mut client = client();
    client.is_here("Lou");
    client.command("saveclone Lou");

    client
        .open(Toolbox::PANEL)
        .tab("Wardrobe")
        .click("Clear all looks");
    assert!(client.question().is_some());
    client.say_yes();

    assert!(
        client
            .open(Toolbox::PANEL)
            .tab("Wardrobe")
            .shows("Nothing here yet. You can keep another user's look with :saveclone.")
    );
}

#[test]
fn a_key_runs_what_the_player_wrote() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Keys").click("Add a key");
    client.press(Key::F7);
    client.open(Toolbox::PANEL).write("", ":walkblock");
    client.press(Key::F7);
    assert!(client.did(|| Chat.run(":walkblock")));
}

#[test]
fn function_key_commands_assign_clear_and_bulk_clear() {
    let mut client = client();
    client.command("f1 hello");
    assert!(client.did(|| Chat.notice("Hotkey ready!")));
    client.press(Key::F1);
    assert!(client.did(|| Chat.run("hello")));

    client.command("f1");
    assert!(client.did(|| Chat.notice("Hotkey cleaned!")));
    let runs = count_calls(&client, "Chat.run(\"hello\")");
    client.press(Key::F1);
    assert_eq!(count_calls(&client, "Chat.run(\"hello\")"), runs);

    let mut another_client = Client::with(Toolbox::default());
    another_client.command("f2 goodbye");
    another_client.command("hkclear");
    another_client.press(Key::F2);
    assert!(!another_client.did(|| Chat.run("goodbye")));
    assert!(another_client.did(|| Chat.notice("All key assignments cleared")));
}

#[test]
fn function_keys_five_through_twelve_can_be_assigned_with_commands() {
    let mut client = client();
    for (command, key, phrase) in [
        ("f5", Key::F5, "five"),
        ("f6", Key::F6, "six"),
        ("f7", Key::F7, "seven"),
        ("f8", Key::F8, "eight"),
        ("f9", Key::F9, "nine"),
        ("f10", Key::F10, "ten"),
        ("f11", Key::F11, "eleven"),
        ("f12", Key::F12, "twelve"),
    ] {
        client.command(&format!("{command} {phrase}"));
        client.press(key);
        assert!(client.did(|| Chat.run(phrase)));
    }
}

#[test]
fn hkmode_toggles_assigned_keys_to_run_on_release() {
    let mut client = client();
    client.command("f1 hello");
    client.command("hkmode");
    assert!(client.did(|| Chat.notice("Run them when the key goes up: on")));

    client.press(Key::F1);
    let runs = count_calls(&client, "Chat.run(\"hello\")");
    assert_eq!(runs, 0);

    client.happens(KeyRelease { key: Key::F1 });
    assert_eq!(count_calls(&client, "Chat.run(\"hello\")"), 1);
}

#[test]
fn flood_runs_at_the_configured_interval_and_stops_when_leaving() {
    let mut client = client();
    client.command("flooddelay 0");
    assert!(client.did(|| Chat.notice("Flood delay: 100 ms")));
    client.command("flood hello");
    client.wait(Duration::from_millis(110));
    assert!(client.did(|| Chat.say("hello")));

    let messages = count_calls(&client, "Chat.say(\"hello\")");
    client.happens(RoomLeft { id: 1 });
    client.wait(Duration::from_millis(200));
    assert_eq!(count_calls(&client, "Chat.say(\"hello\")"), messages);
}

#[test]
fn flood_without_a_phrase_stops_the_timer() {
    let mut client = client();
    client.command("flooddelay 100");
    client.command("flood again");
    client.wait(Duration::from_millis(110));
    let messages = count_calls(&client, "Chat.say(\"again\")");
    client.command("flood");
    client.wait(Duration::from_millis(200));
    assert_eq!(count_calls(&client, "Chat.say(\"again\")"), messages);
}

#[test]
fn flood_runs_command_lines_instead_of_saying_them() {
    let mut client = client();
    client.command("flooddelay 100");
    client.command("flood :walkblock");
    client.wait(Duration::from_millis(110));

    assert!(client.walk((4, 5)).is_cancelled());
    assert_eq!(count_calls(&client, "Chat.say(\":walkblock\")"), 0);
    assert!(client.did(|| Chat.notice("Do not walk: on")));
}

#[test]
fn flood_configuration_does_not_survive_a_client_restart() {
    let mut client = client();
    client.command("flooddelay 100");
    client.command("flood temporary");
    client.restart();
    client.wait(Duration::from_millis(200));
    assert!(!client.did(|| Chat.say("temporary")));
}

#[test]
fn new_command_names_open_floor_editor_and_copy_ids_without_the_number_panel() {
    let mut client = client();
    client.command("bcfloor");
    assert!(client.did(|| Page::FloorEditor.open()));

    let user = client.is_here("Pip");
    client.click("Pip");
    client.command("copyid");
    assert!(client.did(|| Clipboard.write(user.id)));
}

#[test]
fn showinfo_toggles_the_user_and_furni_information() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    let general = window.tab("General");
    assert!(general.shows("Show IDs and positions"));
    assert!(
        general.shows(
            "IDs, X/Y/Z positions, rotation and state appear in user and furni information."
        )
    );

    client.command("showinfo");
    assert!(client.did(|| Chat.notice("Show IDs and positions: on")));
}

#[test]
fn advanced_quest_viewer_button_is_independent_of_showinfo() {
    let mut client = client();
    assert!(
        client
            .open(Toolbox::PANEL)
            .tab("General")
            .shows("Advanced Quest Viewer")
    );
    client.command("showinfo");
    assert!(
        client
            .open(Toolbox::PANEL)
            .tab("General")
            .shows("Advanced Quest Viewer")
    );
}

#[test]
fn zoomf_sets_or_resets_the_fixed_room_size() {
    let mut client = client();
    client.command("zoomf 180");
    assert!(client.did(|| Camera.set_zoom_percent(180)));

    client.command("zoomf");
    assert!(client.did(|| Camera.set_zoom(Zoom::Normal)));
}

#[test]
fn book_and_calendar_commands_open_their_extras_pages() {
    let mut client = client();
    client.command("safetybook");
    assert!(client.did(|| Page::SafetyBook.open()));
    client.command("habboway");
    assert!(client.did(|| Page::RuleBook.open()));
    client.command("calendar");
    assert!(client.did(|| Page::Calendar.open()));
}

#[test]
fn rr_reloads_the_current_room() {
    let mut client = client();
    client.command("rr");
    assert!(client.did(|| Room.reload()));
}

#[test]
fn furnimark_marks_matching_codes_and_ids_until_cleared() {
    let mut client = client();
    let by_code = client.room_has("xmas_c17_girl");
    let by_id = client.room_has("xmas_c17_doll2");
    client.command(&format!("furnimark xmas_c17_girl {}", by_id.id.number));

    assert!(client.did(|| {
        Scenery.paint(
            &Things::OneFurni(by_code.id),
            &Paint::new().outline(Color::YELLOW),
        )
    }));
    assert!(client.did(|| {
        Scenery.paint(
            &Things::OneFurni(by_id.id),
            &Paint::new().outline(Color::YELLOW),
        )
    }));
    client.command("fmclear");
    assert!(client.did(|| Scenery.clean(&Things::OneFurni(by_code.id))));
    assert!(client.did(|| Scenery.clean(&Things::OneFurni(by_id.id))));
}

#[test]
fn furnimarkclear_alias_clears_marks() {
    let mut client = client();
    let furni = client.room_has("xmas_c17_girl");
    client.command("furnimark xmas_c17_girl");

    client.command("furnimarkclear");

    assert!(client.did(|| Scenery.clean(&Things::OneFurni(furni.id))));
}

#[test]
fn furnimarks_are_removed_when_leaving_the_room() {
    let mut client = client();
    let furni = client.room_has("xmas_c17_girl");
    client.command("furnimark xmas_c17_girl");
    assert!(client.did(|| {
        Scenery.paint(
            &Things::OneFurni(furni.id),
            &Paint::new().outline(Color::YELLOW),
        )
    }));

    client.happens(RoomLeft { id: 1 });
    assert!(client.did(|| Scenery.clean(&Things::OneFurni(furni.id))));
}

#[test]
fn furnimark_all_marks_every_furni_of_the_selected_technical_code() {
    let mut client = client();
    let selected = client.room_has("xmas_c17_girl");
    let same_code = client.room_has("xmas_c17_girl");
    client.click(&selected);
    client.command("furnimark all");

    for furni in [selected, same_code] {
        assert!(client.did(|| {
            Scenery.paint(
                &Things::OneFurni(furni.id),
                &Paint::new().outline(Color::YELLOW),
            )
        }));
    }
}

#[test]
fn furnimark_code_matches_all_color_variants() {
    let mut client = client();
    let color_ten = client.room_has("present_wrap*10");
    let color_eight = client.room_has("present_wrap*8");
    client.command("furnimark present_wrap");

    for furni in [&color_ten, &color_eight] {
        assert!(client.did(|| {
            Scenery.paint(
                &Things::OneFurni(furni.id),
                &Paint::new().outline(Color::YELLOW),
            )
        }));
    }
}

#[test]
fn furnimark_all_includes_all_color_variants_of_selected_furni() {
    let mut client = client();
    let selected = client.room_has("present_wrap*10");
    let other_color = client.room_has("present_wrap*8");
    client.click(&selected);
    client.command("furnimark all");

    for furni in [&selected, &other_color] {
        assert!(client.did(|| {
            Scenery.paint(
                &Things::OneFurni(furni.id),
                &Paint::new().outline(Color::YELLOW),
            )
        }));
    }
}

#[test]
fn furnirem_hides_by_code_or_id_and_frclear_restores_them() {
    let mut client = client();
    let by_code = client.room_has("xmas_c17_girl");
    let by_id = client.room_has("xmas_c17_doll2");
    client.command(&format!("furnirem xmas_c17_girl {}", by_id.id.number));

    for furni in [&by_code, &by_id] {
        assert!(
            client.did(|| { Scenery.paint(&Things::OneFurni(furni.id), &Paint::new().hide()) })
        );
    }

    client.command("frclear");
    for furni in [&by_code, &by_id] {
        assert!(client.did(|| Scenery.clean(&Things::OneFurni(furni.id))));
    }
}

#[test]
fn furniremclear_alias_restores_hidden_furni() {
    let mut client = client();
    let furni = client.room_has("xmas_c17_girl");
    client.command("furnirem xmas_c17_girl");
    assert!(client.did(|| Scenery.paint(&Things::OneFurni(furni.id), &Paint::new().hide())));

    client.command("furniremclear");

    assert!(client.did(|| Scenery.clean(&Things::OneFurni(furni.id))));
}

#[test]
fn furnirem_code_matches_all_color_variants() {
    let mut client = client();
    let color_ten = client.room_has("present_wrap*10");
    let color_eight = client.room_has("present_wrap*8");
    client.command("furnirem present_wrap");

    for furni in [&color_ten, &color_eight] {
        assert!(
            client.did(|| { Scenery.paint(&Things::OneFurni(furni.id), &Paint::new().hide()) })
        );
    }

    client.command("frclear");
}

#[test]
fn furnirem_all_includes_all_color_variants_of_selected_furni() {
    let mut client = client();
    let selected = client.room_has("present_wrap*10");
    let other_color = client.room_has("present_wrap*8");
    client.click(&selected);
    client.command("furnirem all");

    for furni in [&selected, &other_color] {
        assert!(
            client.did(|| { Scenery.paint(&Things::OneFurni(furni.id), &Paint::new().hide()) })
        );
    }

    client.command("frclear");
}

#[test]
fn furnirem_all_hides_every_furni_of_the_selected_technical_code() {
    let mut client = client();
    let selected = client.room_has("xmas_c17_girl");
    let same_code = client.room_has("xmas_c17_girl");
    client.click(&selected);
    client.command("furnirem all");

    for furni in [&selected, &same_code] {
        assert!(
            client.did(|| { Scenery.paint(&Things::OneFurni(furni.id), &Paint::new().hide()) })
        );
    }

    client.command("frclear");
    for furni in [&selected, &same_code] {
        assert!(client.did(|| Scenery.clean(&Things::OneFurni(furni.id))));
    }
}

#[test]
fn plant_timer_is_not_scheduled_while_idle() {
    let mut client = client();
    client.wait(Duration::from_secs(2));
    assert_eq!(
        client
            .done()
            .iter()
            .filter(|done| done.as_str().starts_with("Clock.wake("))
            .count(),
        0,
        "the plant helper should not wake on a timer before :tplants is used"
    );
}

#[test]
fn copying_settings_from_the_gui_uses_an_interface_alert() {
    let mut client = client();
    client
        .open(Toolbox::PANEL)
        .tab("General")
        .click("Copy them");
    assert!(client.did(|| Notifications.alert("HPlus", "Your settings are copied")));
}

#[test]
fn wired_click_block_option_and_command_are_available() {
    let mut client = client();
    assert!(
        client
            .open(Toolbox::PANEL)
            .tab("Actions")
            .shows("Block wired clicks on users")
    );
    client.command("wcublock");
    assert!(client.did(|| Chat.notice("Block wired clicks on users: on")));
    client.command("wcublock");
    assert!(client.did(|| Chat.notice("Block wired clicks on users: off")));
}

#[test]
fn chooser_commands_unlock_and_open_their_chooser() {
    let mut client = client();

    client.command("furni");
    assert!(client.did(|| Page::FurniList.unlock()));
    assert!(client.did(|| Page::FurniList.open()));

    client.command("chooser");
    assert!(client.did(|| Page::UserList.unlock()));
    assert!(client.did(|| Page::UserList.open()));
    assert!(client.did(|| Pointer.set_user_chooser_wired_click(false)));
    client.happens(Closed {
        page: Page::UserList,
    });
    assert!(client.did(|| Pointer.reset_user_chooser_wired_click()));
}

#[test]
fn clickuser_works_while_wired_user_clicks_are_blocked() {
    let mut client = client();
    let user = client.is_here("Pip");
    client.command("wcublock");
    client.command("clickuser Pip");
    assert!(client.did(|| Avatar.click(user.index)));
}

#[test]
fn mpu_debug_without_detected_backgrounds_stays_private() {
    let mut client = client();
    client.command("mpudebug");
    assert!(client.did(|| Chat.notice("No ads_background MPUs were found in this room")));
}

#[test]
fn rewards_require_confirmation_and_throttle_the_badge_pair() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Rewards").click("April Fools 2025 badges");
    assert!(
        window.shows("Use at your own risk. Each reward can only be claimed once per account.")
    );
    assert!(client.question().is_some());
    client.say_yes();
    assert!(client.did(|| Outgoing::RequestABadge.send("oaerOr")));
    assert!(!client.did(|| Outgoing::RequestABadge.send("YhbgMp")));
    client.wait(Duration::from_secs(1));
    assert!(client.did(|| Outgoing::RequestABadge.send("YhbgMp")));
}

#[test]
fn reward_product_buttons_send_the_selected_claim() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    assert!(!window.tab("Rewards").shows("Blue cursed dragon"));
    assert!(!window.tab("Rewards").shows("Purple cursed dragon"));
    window.tab("Rewards").click("Starter chest");
    assert!(client.question().is_some());
    client.say_yes();
    assert!(client.did(|| Outgoing::ClaimProduct.send(("chests", 0))));
}

#[test]
fn furni_commands_accept_numeric_ids() {
    let mut client = client();
    let furni = client.room_has("chair");
    client.command(&format!("clickfurni {}", furni.id));
    assert!(client.did(|| furni.click()));
    client.command(&format!("usefurni {}", furni.id));
    assert!(client.did(|| furni.use_it()));
}

#[test]
fn friendhl_hides_and_restores_the_native_friend_arrival_tag() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    let in_room = window.tab("Room");
    assert!(in_room.shows("Hide the green friend arrival tag"));

    client.command("friendhl");
    assert!(client.did(|| { Scenery.show_name(&Things::Friends, NameTag::Friend, false) }));
    assert!(client.did(|| Chat.notice("Hide the green friend arrival tag: on")));

    client.command("friendhl");
    assert!(client.did(|| { Scenery.show_name(&Things::Friends, NameTag::Friend, true) }));
    assert!(client.did(|| Chat.notice("Hide the green friend arrival tag: off")));
}

#[test]
fn room_arrival_alerts_match_selected_names_and_relationships() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window
        .tab("Room")
        .write("Users to alert on arrival", "[Lou]")
        .toggle("Alert when friends enter")
        .pick("Friends to alert", "Only friends with a relationship");

    let lou = client.enters(User {
        name: "Lou".into(),
        ..User::default()
    });
    assert!(client.did(|| {
        Notifications.show_with(
            "Lou has entered the room",
            NotificationPicture::Face(lou.look.clone()),
        )
    }));
    assert!(client.did(|| Sound::CuckooClock.play()));

    let friend_without_relation = client.enters(User {
        name: "Mira".into(),
        is_friend: true,
        ..User::default()
    });
    assert!(!client.did(|| {
        Notifications.show_with(
            "Mira has entered the room",
            NotificationPicture::Face(friend_without_relation.look.clone()),
        )
    }));

    let related_friend = client.enters(User {
        name: "Ari".into(),
        is_friend: true,
        relationship: Some(Relationship::Heart),
        ..User::default()
    });
    assert!(client.did(|| {
        Notifications.show_with(
            "Ari has entered the room",
            NotificationPicture::Face(related_friend.look.clone()),
        )
    }));
    assert!(client.did(|| Sound::CuckooClock.play()));
}

#[test]
fn arrivals_without_an_enabled_alert_do_not_play_a_sound() {
    let mut client = client();
    client.enters(User {
        name: "Mira".into(),
        is_friend: true,
        ..User::default()
    });
    assert!(!client.did(|| Sound::CuckooClock.play()));
}

#[test]
fn a_named_friend_alerts_even_when_friend_alerts_are_disabled() {
    let mut client = client();
    {
        let mut window = client.open(Toolbox::PANEL);
        let room = window.tab("Room");
        assert!(!room.shows("Friends to alert"));
        room.write("Users to alert on arrival", "[Mira]");
    }
    let mira = client.enters(User {
        name: "Mira".into(),
        is_friend: true,
        ..User::default()
    });
    assert!(client.did(|| {
        Notifications.show_with(
            "Mira has entered the room",
            NotificationPicture::Face(mira.look.clone()),
        )
    }));
    assert!(client.did(|| Sound::CuckooClock.play()));
}

#[test]
fn chat_alarm_matches_adjacent_and_spaced_bracketed_words() {
    for words in ["[hola][cobijita]", "[hola] [cobijita]"] {
        let mut client = client();
        client
            .open(Toolbox::PANEL)
            .tab("Chat")
            .write("Ring when they say", words);

        client.says("Me", "hola");
        assert!(client.did(|| Sound::CuckooClock.play()), "list: {words}");
    }
}

#[test]
fn room_arrival_alert_matches_adjacent_and_spaced_bracketed_names() {
    for names in ["[Lou][Mira]", "[Lou] [Mira]"] {
        let mut client = client();
        client
            .open(Toolbox::PANEL)
            .tab("Room")
            .write("Users to alert on arrival", names);

        let mira = client.enters("Mira");
        assert!(client.did(|| {
            Notifications.show_with(
                "Mira has entered the room",
                NotificationPicture::Face(mira.look.clone()),
            )
        }));
        assert!(client.did(|| Sound::CuckooClock.play()));
    }
}

#[test]
fn room_arrival_alert_names_support_partial_wildcards() {
    let mut prefix = client();
    prefix
        .open(Toolbox::PANEL)
        .tab("Room")
        .write("Users to alert on arrival", "[Lilith*]");
    let lilith = prefix.enters("LilithExample");
    assert!(prefix.did(|| {
        Notifications.show_with(
            "LilithExample has entered the room",
            NotificationPicture::Face(lilith.look.clone()),
        )
    }));

    let mut middle = client();
    middle
        .open(Toolbox::PANEL)
        .tab("Room")
        .write("Users to alert on arrival", "[*Lilith*]");
    let rain = middle.enters("RainLilithExample");
    assert!(middle.did(|| {
        Notifications.show_with(
            "RainLilithExample has entered the room",
            NotificationPicture::Face(rain.look.clone()),
        )
    }));

    let mut not_prefix = client();
    not_prefix
        .open(Toolbox::PANEL)
        .tab("Room")
        .write("Users to alert on arrival", "[Lilith*]");
    not_prefix.enters("RainLilithExample");
    assert!(!not_prefix.did(|| Sound::CuckooClock.play()));
}

#[test]
fn the_room_arrival_sound_can_be_selected() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Room").pick("Sound", "Camera shutter");
    assert!(client.did(|| Sound::CameraShutter.play()));
}
