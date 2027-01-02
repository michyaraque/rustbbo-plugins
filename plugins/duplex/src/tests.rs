use plugins::testing::Client;

use super::*;

const SMALL: &str = r#"{"furni": [
    {"id": 1, "className": "lamp", "location": {"x": 0, "y": 0, "z": 0}, "rotation": 2},
    {"id": 2, "className": "chair", "location": {"x": 1, "y": 0, "z": 1.5}, "rotation": 4}], "wired": {}}"#;

/// Puts it in the room, with what the client knows of it.
fn room_has(client: &mut Client<Presets>, class: &str) -> i32 {
    let id = client.room_has(class).id;
    client.when(|| Wired.furni_values(id), Vec::<FurniValue>::new());
    id.number
}

fn client() -> Client<Presets> {
    let mut client = Client::with(Presets::default());
    for class in build::STACKING_TILES.into_iter().chain(["lamp", "chair", "wf_trg_says_something"]) {
        let known = FurniClass { code: class.into(), name: class.into(), width: 1, length: 1, ..FurniClass::default() };
        client.when(|| Furniture.class_named(class), Some(known));
    }
    client.room_is_mine();
    room_has(&mut client, "tile_stackmagic2");
    client.builders_lend("lamp");
    client
}

fn wait(client: &mut Client<Presets>, seconds: u64) {
    client.wait(Duration::from_secs(seconds));
}

/// With a preset that was left among its files.
fn with_preset() -> Client<Presets> {
    let mut client = client();
    Storage.write_bytes("Small.json", SMALL.as_bytes());
    client.restart();
    choose_row(&mut client, 0);
    wait(&mut client, 4);
    client
}

fn choose_row(client: &mut Client<Presets>, row: i32) {
    client.open(Presets::PANEL).on_canvas("presets").click_canvas((40, 10 + row * 22));
}

#[test]
fn a_file_is_only_read_when_it_is_chosen() {
    let mut client = client();
    for name in ["zebra.json", "Apple_tree.json", "Broken.json"] {
        Storage.write_bytes(name, if name == "Broken.json" { b"hello" } else { SMALL.as_bytes() });
    }
    client.restart();
    wait(&mut client, 4);
    assert!(names(&client).is_empty() && client.plugin().work.is_none(), "nothing is read at the start");
    assert_eq!(line(&client), "3 presets");
    let shown = |client: &Client<Presets>| {
        let Presets { rows, library, .. } = client.plugin();
        rows.iter().map(|row| library.name_of(row).unwrap().to_owned()).collect::<Vec<_>>()
    };
    assert_eq!(shown(&client), ["Apple tree", "Broken", "zebra"]);

    choose_row(&mut client, 2);
    assert_eq!(client.plugin().opening.as_deref(), Some("zebra"));
    client.open(Presets::PANEL).click("stop_button");
    assert!(client.plugin().work.is_none() && Storage.names().contains(&"zebra.json".to_owned()), "it can be chosen again");

    choose_row(&mut client, 2);
    wait(&mut client, 4);
    assert_eq!(names(&client), ["zebra"]);
    assert_eq!(client.plugin().chosen.as_ref().map(|chosen| chosen.name.as_str()), Some("zebra"));
    assert_eq!(shown(&client), ["Apple tree", "Broken", "zebra"], "it stays in its place");
    client.open(Presets::PANEL).write("words", "TREE");
    assert_eq!(shown(&client), ["Apple tree"]);
}

/// Picks something of the menu of the folders.
fn pick_folder(client: &mut Client<Presets>, option: &str) {
    client.open(Presets::PANEL).pick("folder_menu", option);
}

fn line(client: &Client<Presets>) -> String {
    client.plugin().line()
}

fn names(client: &Client<Presets>) -> Vec<String> {
    client.plugin().library.entries.iter().map(|entry| entry.name.clone()).collect()
}

/// The furni of the plugin appear in the room, as when the hotel puts them.
fn appears(client: &mut Client<Presets>, class: &str, tile: (i32, i32)) {
    let mut furni = client.room_has(class);
    furni.tile = Some(tile.into());
    client.happens(FurniAdded { furni });
}

#[test]
fn a_file_that_was_left_becomes_a_preset_and_stays() {
    let mut client = with_preset();
    assert_eq!(names(&client), ["Small"]);
    assert!(!Storage.names().contains(&"Small.json".to_owned()), "it is kept with the others now");
    assert!(client.plugin().chosen.is_some());
    let drawn = |client: &mut Client<Presets>, canvas: &str| {
        let figures = client.open(Presets::PANEL).on_canvas(canvas).canvas();
        format!("{figures:?}")
    };
    assert!(drawn(&mut client, "heading").contains("2 furni, 0 wired, 2 x 1"));
    assert!(drawn(&mut client, "needs").contains("0 of 1"), "there is no chair");
    assert!(drawn(&mut client, "presets").contains("1 KB"));
    client.restart();
    wait(&mut client, 4);
    assert_eq!(names(&client), ["Small"]);
}

#[test]
fn a_file_that_is_not_a_preset_stays_where_it_is() {
    let mut client = client();
    Storage.write_bytes("One.json", b"hello");
    client.restart();
    choose_row(&mut client, 0);
    wait(&mut client, 4);
    assert!(names(&client).is_empty() && Storage.names().contains(&"One.json".to_owned()));
    assert_eq!(line(&client), "\"One.json\" is not a preset.");
}

#[test]
fn a_preset_goes_to_another_folder_and_is_deleted_after_asking() {
    let mut client = with_preset();
    pick_folder(&mut client, "New folder...");
    client.open(Presets::PANEL).write("folder_name", "Games/Mazes").click("folder_done");
    assert_eq!(names(&client), ["Games/Mazes/Small"]);
    assert_eq!(client.plugin().rows.len(), 3, "its folders are open");
    pick_folder(&mut client, "No folder");
    assert_eq!(names(&client), ["Small"]);
    pick_folder(&mut client, "Games/Mazes");
    pick_folder(&mut client, "Delete this preset...");
    assert_eq!(names(&client), ["Games/Mazes/Small"], "it asks first");
    client.say_yes();
    assert!(names(&client).is_empty() && client.plugin().chosen.is_none());
}

#[test]
fn the_sides_of_the_window_take_the_place_of_one_another() {
    let mut client = with_preset();
    client.open(Presets::PANEL).click("settings_button");
    assert_eq!(client.plugin().side, Side::Settings);
    client.open(Presets::PANEL).pick("moving_menu", "100 ms").pick("tile_menu", "2 x 2").toggle("wired_checkbox");
    let settings = client.plugin().settings.clone();
    assert_eq!((settings.moving, settings.tile, settings.sets_wired), (100, Some((2, 2)), false));
    client.open(Presets::PANEL).click("usual_button");
    assert_eq!((client.plugin().settings.moving, client.plugin().settings.sets_wired), (60, true));
    client.open(Presets::PANEL).click("log_button");
    assert_eq!(client.plugin().side, Side::Log);
    client.open(Presets::PANEL).click("log_button");
    assert_eq!(client.plugin().side, Side::Preview);
}

#[test]
fn it_shows_the_preset_under_the_pointer_and_builds_it_where_you_leave_it() {
    let mut client = with_preset();
    client.has_furni("chair");
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.open(Presets::PANEL).click("build_button");
    wait(&mut client, 1);
    assert!(!client.is_open(Presets::PANEL));
    assert!(client.is_open(Presets::PICKER));
    assert!(client.open(Presets::PICKER).shows("Click the floor to leave the preset there."));
    let ghost = |code, tile, direction, height| {
        Ghost::new(code, tile).direction(direction).height(height).opacity(65).show();
    };
    assert!(client.did(|| ghost("lamp", (4, 5), Direction::East, 0.0)));
    assert!(client.did(|| ghost("chair", (5, 5), Direction::South, 1.5)));
    assert!(!client.open(Presets::PICKER).is_enabled("build_button"), "it still goes with the pointer");
    assert!(client.click_tile((4, 5)).is_cancelled(), "you do not walk there");
    client.when(|| Pointer.tile(), Some(Tile { x: 1, y: 1 }));
    wait(&mut client, 1);
    assert_eq!((corner(&client), client.plugin().work.is_none()), ((4, 5), true), "it waits there for you");
    client.open(Presets::PICKER).click("build_button");
    assert!(!client.is_open(Presets::PANEL) && tells_how_far(&mut client), "in the same small window");
    assert!(!client.did(|| Scenery.remove_ghosts()), "it is seen until the real one is there");

    wait(&mut client, 2);
    let faint = Ghost::new("lamp", (4, 5)).direction(Direction::East).height(0.0).opacity(40);
    assert!(client.done().iter().any(|call| call.contains("change_ghost") && call.contains(&format!("{faint:?}"))), "{:?}", client.done());
    let told = client.done().join("\n");
    assert!(told.contains("Inventory.place_lent_at(\"lamp\""), "{told}");
    assert!(told.contains("Inventory.place_looking("), "{told}");
    let piles: Vec<_> = client.done().iter().filter(|call| call.contains("place_l")).cloned().collect();
    assert_eq!(piles.len(), 2, "{piles:?}");
    appears(&mut client, "lamp", pile(&piles[0]));
    appears(&mut client, "chair", pile(&piles[1]));
    wait(&mut client, 60);
    assert!(client.plugin().work.is_none(), "it ends");
    assert!(client.did(|| Scenery.remove_ghosts()) && client.plugin().site.is_none());
    assert!(client.open(Presets::PICKER).shows("Preset built: 2 of 2 furni."));
    client.open(Presets::PICKER).click("log_button");
    assert!(client.is_open(Presets::PANEL) && client.plugin().side == Side::Log);
    client.open(Presets::PICKER).click("stop_button");
    assert!(!client.is_open(Presets::PICKER));
    let told = "Preset built: 2 of 2 furni. Furni that could not be moved to their place: 2.";
    assert!(client.did(|| Notifications.show(told)), "the pretend hotel moves nothing");
}

/// The tile of a call, as it is written: `Inventory.place_looking(1002, (0, 1), North)`.
fn pile(call: &str) -> (i32, i32) {
    let (x, y) = call.split_once(", (").and_then(|(_, rest)| rest.split_once(')')?.0.split_once(", ")).unwrap();
    (x.parse().unwrap(), y.parse().unwrap())
}

/// The preset whose place is being chosen.
fn placed(client: &Client<Presets>) -> &Placement {
    client.plugin().picking.as_ref().and_then(|picking| picking.placement.as_ref()).expect("its place is being chosen")
}

fn corner(client: &Client<Presets>) -> (i32, i32) {
    placed(client).corner.expect("it is seen somewhere")
}

/// Whether the small window has the bar of the building.
fn tells_how_far(client: &mut Client<Presets>) -> bool {
    client.is_open(Presets::PICKER) && format!("{:?}", client.open(Presets::PICKER).on_canvas("follower_bar").canvas()).contains(" %")
}

/// The words and the colours of the small window.
fn legend(client: &mut Client<Presets>) -> String {
    format!("{:?}", client.open(Presets::PICKER).on_canvas("placer_wheel").canvas())
}

#[test]
fn the_arrows_push_what_was_left_and_the_right_button_takes_it_again() {
    let mut client = with_preset();
    client.when(|| Camera.is_mirrored(), false);
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.command("dbuild");
    wait(&mut client, 1);
    let press = |client: &mut Client<Presets>, key| client.happens(KeyPress::new(key, Held::default())).is_cancelled();
    assert!(!press(&mut client, Key::Up), "it goes with the pointer: the key is of the client");
    client.open(Presets::PICKER).on_canvas("placer_pad").click_canvas((77, 23));
    assert_eq!(corner(&client), (4, 5));
    client.click_tile((6, 5));
    assert!(press(&mut client, Key::Up) && corner(&client) == (6, 4));
    client.open(Presets::PICKER).on_canvas("placer_pad").click_canvas((77, 77));
    assert_eq!(corner(&client), (7, 4), "the arrow that points down to the right");
    for _ in 0..20 {
        press(&mut client, Key::Left);
    }
    assert_eq!(corner(&client), (-1, 4), "one tile of it stays in the room");
    client.click_tile((2, 2));
    assert_eq!(corner(&client), (2, 2), "another click takes it there");

    let right_click = |client: &mut Client<Presets>| {
        let click = RightClick::new(Target::Nothing, None, Held::default());
        assert!(client.happens(click).is_cancelled());
    };
    right_click(&mut client);
    wait(&mut client, 1);
    assert_eq!((corner(&client), placed(&client).is_left), ((4, 5), false), "it goes with the pointer again");
    right_click(&mut client);
    assert!(client.plugin().picking.is_none() && client.is_open(Presets::PANEL));
}

#[test]
fn it_turns_around_its_middle_once_it_is_left() {
    let mut client = client();
    let lamp = |id: i32, x: i32| format!(r#"{{"id": {id}, "className": "lamp", "location": {{"x": {x}, "y": 0, "z": 0}}, "rotation": 0}}"#);
    let row = (0..5).map(|x| lamp(x + 1, x)).collect::<Vec<_>>().join(",");
    Storage.write_bytes("Row.json", format!(r#"{{"furni": [{row}], "wired": {{}}}}"#).as_bytes());
    client.restart();
    choose_row(&mut client, 0);
    wait(&mut client, 4);
    client.when(|| Pointer.tile(), Some(Tile { x: 2, y: 5 }));
    client.command("dbuild");
    wait(&mut client, 1);
    client.open(Presets::PICKER).click("turn_button");
    wait(&mut client, 1);
    assert_eq!(corner(&client), (2, 5), "it begins under the pointer");
    client.open(Presets::PICKER).click("turn_button");
    client.click_tile((2, 5));
    wait(&mut client, 1);
    client.open(Presets::PICKER).click("turn_button");
    wait(&mut client, 1);
    assert_eq!((corner(&client), placed(&client).outline.size), ((4, 3), (1, 5)));
    client.open(Presets::PICKER).click("turn_button");
    wait(&mut client, 1);
    assert_eq!((corner(&client), placed(&client).outline.size), ((2, 5), (5, 1)), "and back to where it was");
}

#[test]
fn the_colours_tell_what_would_not_be_right() {
    let mut client = with_preset();
    let table = client.room_has("table");
    let tile = table.tile.unwrap();
    client.when(|| Furniture.shape("table"), Some(FurniShape { height: 1.0, directions: Vec::new() }));
    client.when(|| Furniture.shape("lamp"), Some(FurniShape { height: 1.0, directions: Vec::new() }));
    client.when(|| Pointer.tile(), Some(tile));
    client.command("dbuild");
    wait(&mut client, 2);
    let seen = legend(&mut client);
    assert!(seen.contains("On other furni: 1") && seen.contains("Missing: 1") && !seen.contains("Outside"), "{seen}");
    let tinted = |client: &Client<Presets>, class: &str, x: i32, color: u32| {
        let color = format!("tint: Some({:?})", Color::of(color));
        let is_it = |call: &String| call.contains(&format!("code: \"{class}\", tile: ({x}, ")) && call.contains(&color);
        client.done().iter().rev().any(is_it)
    };
    assert!(tinted(&client, "lamp", tile.x, 0xff_9a_1f) && tinted(&client, "chair", tile.x + 1, 0xb7_5c_ff), "{:?}", client.done());

    client.has_furni("chair");
    client.happens(InventoryLoaded { part: Belongings::Furni });
    client.click_tile((11, 5));
    wait(&mut client, 1);
    let seen = legend(&mut client);
    assert!(seen.contains("Outside the floor: 1") && !seen.contains("On other") && !seen.contains("Missing"), "{seen}");
    assert!(tinted(&client, "chair", 12, 0xff_45_3a), "{:?}", client.done());
    client.click_tile((5, 5));
    assert!(legend(&mut client).contains("Everything fits here."));
}

#[test]
fn what_is_outside_is_left_out_only_when_the_settings_say_so() {
    let mut client = with_preset();
    client.has_furni("chair");
    client.open(Presets::PANEL).click("settings_button").toggle("skip_checkbox");
    client.command("dbuild");
    client.click_tile((11, 5));
    assert!(!client.open(Presets::PICKER).is_enabled("build_button"));
    client.click_tile((10, 5));
    assert!(client.open(Presets::PICKER).is_enabled("build_button"));
}

/// With a preset of so many lamps, in piles.
fn with_lamps(count: i32) -> Client<Presets> {
    let mut client = client();
    let lamp = |id: i32| {
        let (x, y, z) = (id % 8, id / 8 % 8, id / 64);
        format!(r#"{{"id": {}, "className": "lamp", "location": {{"x": {x}, "y": {y}, "z": {z}}}, "rotation": 0}}"#, id + 1)
    };
    let all = (0..count).map(lamp).collect::<Vec<_>>().join(",");
    Storage.write_bytes("Lamps.json", format!(r#"{{"furni": [{all}], "wired": {{}}}}"#).as_bytes());
    client.restart();
    choose_row(&mut client, 0);
    wait(&mut client, 20);
    client
}

#[test]
fn a_large_preset_is_seen_whole_once_it_stays() {
    let mut client = with_lamps(1_500);
    client.when(|| Pointer.tile(), Some(Tile { x: 1, y: 1 }));
    client.command("dbuild");
    wait(&mut client, 2);
    let count = |client: &Client<Presets>, call: &str| client.done().iter().filter(|done| done.contains(call)).count();
    assert_eq!(count(&client, "place_ghost"), 1_000, "{}", line(&client));
    assert!(legend(&mut client).contains("Showing 1000 of 1500 furni."));
    client.forget();
    client.click_tile((1, 1));
    wait(&mut client, 2);
    assert_eq!((count(&client, "place_ghost"), legend(&mut client).contains("Showing")), (500, false));
    client.forget();
    client.press(Key::Escape);
    wait(&mut client, 1);
    assert_eq!((count(&client, "remove_ghost("), placed(&client).is_left), (500, false), "it is light again to follow the pointer");
}

#[test]
fn the_preset_stays_seen_through_until_the_real_furni_come() {
    let mut client = with_lamps(100);
    client.command("dbuild 1 1");
    wait(&mut client, 1);
    let count = |client: &Client<Presets>, call: &str| client.done().iter().filter(|done| done.contains(call)).count();
    assert_eq!(count(&client, "place_ghost"), 100, "also when its place was written");
    assert!(client.is_open(Presets::PICKER) && client.open(Presets::PICKER).shows("Stop"));
    client.forget();
    client.open(Presets::PICKER).toggle("site_checkbox");
    wait(&mut client, 1);
    assert!(client.did(|| Scenery.remove_ghosts()) && count(&client, "place_ghost") == 0);
    client.open(Presets::PICKER).toggle("site_checkbox");
    wait(&mut client, 1);
    assert_eq!(count(&client, "place_ghost"), 100);
    client.forget();
    client.close(Presets::PICKER);
    wait(&mut client, 1);
    assert!(client.plugin().work.is_some(), "it goes on without its window");
    client.open(Presets::PICKER).click("stop_button");
    assert!(client.plugin().work.is_none() && client.did(|| Scenery.remove_ghosts()));
    assert!(client.open(Presets::PICKER).shows(STOPPED));
}

#[test]
fn another_preset_takes_the_place_of_the_one_that_was_seen() {
    let mut client = with_preset();
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.command("dbuild");
    wait(&mut client, 1);
    choose_row(&mut client, 0);
    assert!(client.plugin().picking.is_none() && client.did(|| Scenery.remove_ghosts()));
}

#[test]
fn escape_and_the_right_button_leave_everything_as_it_was() {
    let mut client = with_preset();
    client.command("dbuild");
    assert!(client.plugin().picking.is_some());
    client.press(Key::Escape);
    assert!(client.plugin().picking.is_none() && client.is_open(Presets::PANEL));
    assert!(!client.click_tile((4, 5)).is_cancelled() && client.plugin().work.is_none());
}

#[test]
fn an_area_is_saved_with_two_clicks() {
    let mut client = client();
    room_has(&mut client, "chair");
    let save = |client: &mut Client<Presets>| {
        client.command("dsave Corner");
        client.click_tile((9, 9));
        client.click_tile((0, 0));
        wait(client, 3);
        assert_eq!(names(client), ["Corner"]);
    };
    save(&mut client);
    let unheard = "The preset \"Corner\" is saved. What hangs on the walls is not saved. Go out of the room, come back and save it again.";
    assert!(client.did(|| Notifications.show(unheard)));
    arrives(&mut client, Incoming::RoomReady, Vec::new());
    save(&mut client);
    assert!(client.did(|| Notifications.show("The preset \"Corner\" is saved.")));

    client.restart();
    let before = Storage.read_bytes("presets-0.bin");
    save(&mut client);
    let kept = "\"Corner\" stays as it was: the hotel only tells what hangs on the walls and the texts of the labels when you come in. Go out of the room, come back and save it again.";
    assert!(client.did(|| Notifications.show(kept)), "{:?}", client.done());
    assert_eq!(Storage.read_bytes("presets-0.bin"), before);
}

fn text(text: &str) -> Vec<u8> {
    [(text.len() as u16).to_be_bytes().as_slice(), text.as_bytes()].concat()
}

fn numbers(all: &[i32]) -> Vec<u8> {
    all.iter().flat_map(|number| number.to_be_bytes()).collect()
}

fn arrives(client: &mut Client<Presets>, name: Incoming, body: Vec<u8>) -> bool {
    client.happens(PacketIn::new(name, body)).is_cancelled()
}

#[test]
fn the_club_is_asked_about_once_and_everything_waits_for_it() {
    let mut client = with_preset();
    client.when(|| Hotel.text(CLUB_QUESTION), None);
    client.command("dbuild 4 5");
    client.wait(Duration::from_millis(200));
    let warning = |offer| [numbers(&[0, 7, offer]), text(""), numbers(&[2, 3, 0])].concat();
    assert!(arrives(&mut client, Incoming::BuildersClubPlacementWarning, warning(8)));
    assert_eq!(client.question().as_deref(), Some(CLUB_WORDS));
    client.forget();
    wait(&mut client, 20);
    assert!(client.done().is_empty(), "{:?}", client.done());
    client.say_yes();
    let placed = |offer| Outgoing::BuildersClubPlaceRoomItem.send((7, offer, String::new(), 2, 3, 0, true));
    assert!(client.did(|| placed(8)));
    assert!(arrives(&mut client, Incoming::BuildersClubPlacementWarning, warning(9)));
    assert!(client.question().is_none() && client.did(|| placed(9)));
}

#[test]
fn a_no_about_the_club_stops_the_building() {
    let mut client = with_preset();
    client.when(|| Hotel.text(CLUB_QUESTION), None);
    client.command("dbuild 4 5");
    client.wait(Duration::from_millis(200));
    let warning = [numbers(&[0, 7, 8]), text(""), numbers(&[2, 3, 0])].concat();
    arrives(&mut client, Incoming::BuildersClubPlacementWarning, warning.clone());
    client.say_no();
    assert!(client.plugin().work.is_none() && client.did(|| Notifications.show(STOPPED)));
    assert!(!arrives(&mut client, Incoming::BuildersClubPlacementWarning, warning), "now it is for the client");
}

/// The settings of a trigger, as the hotel sends them.
fn trigger(id: i32) -> Vec<u8> {
    [numbers(&[5, 0, 0, 0, id]), text("hello"), numbers(&[1, 3, 0, 0, 0, 6, 0])].concat()
}

#[test]
fn the_wired_of_the_room_are_read_without_opening_their_windows() {
    let mut client = client();
    let id = room_has(&mut client, "wf_trg_says_something");
    assert!(!arrives(&mut client, Incoming::WiredFurniTrigger, trigger(id)), "it is of the player");
    client.open(Presets::PANEL).write("new_name", "Wired").click("room_button");
    wait(&mut client, 1);
    assert!(client.did(|| Outgoing::Open.send(id)));
    assert!(arrives(&mut client, Incoming::WiredFurniTrigger, trigger(id)));
    wait(&mut client, 1);
    assert!(client.did(|| Outgoing::WiredGetAllVariablesDiffs.send(0)));
    let variable = [numbers(&[9]), text("915"), numbers(&[0]), text("points"), numbers(&[0, 0]), vec![0; 10]].concat();
    let variables = [numbers(&[4]), vec![1], numbers(&[0, 1]), variable].concat();
    assert!(!arrives(&mut client, Incoming::WiredAllVariablesDiffs, variables));
    wait(&mut client, 1);
    let preset = library::tests::read(&client.plugin().library, "Wired").unwrap();
    let wired = &preset.wired.triggers[0];
    assert_eq!((wired.config.as_str(), wired.options.as_slice()), ("hello", [3].as_slice()));
    assert_eq!(preset.wired.variables_map["points"], "915");
}

#[test]
fn the_windows_of_the_wired_are_read_and_the_contracts_are_told() {
    let mut client = client();
    for class in ["wf_ui_cutscene_options", "wf_contract_payment"] {
        let known = FurniClass { code: class.into(), name: class.into(), width: 1, length: 1, ..FurniClass::default() };
        client.when(|| Furniture.class_named(class), Some(known));
    }
    let id = room_has(&mut client, "wf_ui_cutscene_options");
    room_has(&mut client, "wf_contract_payment");
    let [scene, ..] = dialogs::tests::all();
    let message = [numbers(&[id]), scene.clone()].concat();
    assert!(!arrives(&mut client, Incoming::WiredUiConfiguration, message.clone()), "it is of the player");
    client.open(Presets::PANEL).write("new_name", "Scene").click("room_button");
    wait(&mut client, 1);
    assert!(client.did(|| Outgoing::WiredUiGetConfiguration.send(id)));
    assert!(arrives(&mut client, Incoming::WiredUiConfiguration, message));
    wait(&mut client, 2);
    let preset = library::tests::read(&client.plugin().library, "Scene").unwrap();
    assert_eq!(preset.dialogs.iter().map(|dialog| &dialog.settings).collect::<Vec<_>>(), [&scene]);
    let told = "Contracts saved without their settings, because only you can set them up: 1.";
    assert!(line(&client).contains(told), "{}", line(&client));
}

#[test]
fn the_texts_of_the_labels_are_remembered_from_the_door() {
    let mut client = client();
    let known = FurniClass { code: "wf_label".into(), name: "Label".into(), width: 1, length: 1, ..FurniClass::default() };
    client.when(|| Furniture.class_named("wf_label"), Some(known));
    let id = room_has(&mut client, "wf_label");
    let save = |client: &mut Client<Presets>, name: &str| {
        client.open(Presets::PANEL).write("new_name", name).click("room_button");
        wait(client, 2);
        library::tests::read(&client.plugin().library, name).unwrap().labels
    };
    assert!(save(&mut client, "Early").is_empty());
    let told = "Labels saved without their text: 1. Go out of the room, come back and save it again.";
    assert!(line(&client).contains(told), "{}", line(&client));

    let label = labels::tests::label("¡Hola!", 5);
    assert!(!arrives(&mut client, Incoming::RoomReady, numbers(&[0, 0])));
    assert!(!arrives(&mut client, Incoming::FurnitureLabelsAndRegions, labels::tests::told(&[(id, label.clone())])));
    assert_eq!(save(&mut client, "Late").into_iter().map(|one| one.label).collect::<Vec<_>>(), [label]);
    assert!(!arrives(&mut client, Incoming::RoomReady, numbers(&[0, 0])));
    assert!(save(&mut client, "Another").is_empty(), "the numbers of the club are of another furni now");
    assert!(!line(&client).contains("Labels"), "{}", line(&client));
}

#[test]
fn leaving_the_room_stops_it() {
    let mut client = with_preset();
    client.command("dbuild 4 5");
    client.wait(Duration::from_millis(200));
    client.enter_room("The cave");
    assert!(client.plugin().work.is_none());
    assert!(client.did(|| Notifications.show("Stopped: you left the room.")));
}

#[test]
fn each_room_has_its_own_tile_to_drop_the_furni() {
    let mut client = client();
    client.open(Presets::PANEL).click("drop_button");
    client.click_tile((3, 4));
    assert!(client.open(Presets::PANEL).shows("Furni drop at 3, 4"));
    assert_eq!(line(&client), "In this room the furni of a preset drop at 3, 4.");
    client.enter_room("The cave");
    assert!(client.open(Presets::PANEL).shows("Choose where the furni drop"));
}

#[test]
fn closing_the_small_window_stops_the_choosing() {
    let mut client = with_preset();
    client.command("dbuild");
    wait(&mut client, 3);
    assert!(client.plugin().picking.is_some(), "it goes on while the window is open");
    client.close(Presets::PICKER);
    wait(&mut client, 3);
    assert!(client.plugin().picking.is_none() && client.is_open(Presets::PANEL));
}

#[test]
fn no_message_is_sent_faster_than_the_hotel_hears_them() {
    let mut client = client();
    let furni: Vec<_> = (0..80)
        .map(|id| format!(r#"{{"id": {}, "className": "lamp", "location": {{"x": 0, "y": 0, "z": {id}}}, "rotation": 0}}"#, id + 1))
        .collect();
    Storage.write_bytes("Tower.json", format!(r#"{{"furni": [{}], "wired": {{}}}}"#, furni.join(",")).as_bytes());
    client.restart();
    choose_row(&mut client, 0);
    wait(&mut client, 4);
    client.open(Presets::PANEL).click("settings_button").pick("placing_menu", "100 ms");
    client.forget();
    client.command("dbuild 4 5");
    wait(&mut client, 5);
    let sent = client.done().iter().filter(|call| call.contains("place_lent_at")).count();
    assert!((40..=78).contains(&sent), "{sent}");
}

/// Joins a folder of presets, with its folders, as the plugin keeps them: `PRESETS_FROM=… PRESETS_TO=… cargo test --release joins -- --ignored`.
#[test]
#[ignore = "it needs a folder with presets"]
fn joins_a_folder_of_presets() {
    fn all(folder: &std::path::Path, within: &str, found: &mut Vec<(String, std::path::PathBuf)>) {
        for file in std::fs::read_dir(folder).unwrap().map(|file| file.unwrap().path()) {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            if file.is_dir() {
                all(&file, &library::within(within, &name), found);
            } else if let Some(title) = title_of(&name) {
                found.push((library::within(within, &title), file));
            }
        }
    }
    let folder = |name| std::path::PathBuf::from(std::env::var(name).unwrap());
    let (from, to) = (folder("PRESETS_FROM"), folder("PRESETS_TO"));
    let mut client = client();
    let (mut found, mut library) = (Vec::new(), Library::default());
    all(&from, "", &mut found);
    found.sort();
    client.when(|| Storage.names(), Vec::<String>::new());
    for (name, file) in &found {
        let text = String::from_utf8_lossy(&std::fs::read(file).unwrap()).into_owned();
        let length = std::fs::metadata(file).unwrap().len();
        match script::tests::finish(|hand| format::read(hand, text)) {
            Ok(preset) => assert!(library.write(&library.free_name(name), &preset, crate::pack::pack_now(&preset), length), "{name}"),
            Err(why) => println!("not joined: {name}: {why:?}"),
        }
    }
    std::fs::create_dir_all(&to).unwrap();
    let files = library.entries.iter().map(|entry| library::file_named(entry.file)).chain([library::INDEX.to_owned()]);
    let files: BTreeSet<String> = files.collect();
    let mut whole = 0;
    for name in &files {
        let bytes = Storage.read_bytes(name).unwrap();
        whole += bytes.len();
        std::fs::write(to.join(name), bytes).unwrap();
    }
    println!("{} of {} presets in {} files, {} KB", library.entries.len(), found.len(), files.len(), whole / 1_024);
}

fn long_log() -> Journal {
    let mut journal = Journal::default();
    for line in 0..720 {
        journal.add(&Note { weight: Weight::Line, text: format!("Line {line}") });
    }
    journal
}

#[test]
fn the_log_is_written_while_it_grows() {
    let client = client();
    let journal = long_log();
    assert_eq!((journal.count(), journal.before(720, 500).len(), journal.before(100, 500).len()), (720, 500, 100));
    let logs: Vec<_> = Storage.names().into_iter().filter(|name| name.starts_with("log-")).collect();
    let lines_of = |name| Storage.read_bytes(name).unwrap().iter().filter(|byte| **byte == b'\n').count();
    assert_eq!(logs.iter().map(lines_of).collect::<Vec<_>>(), [300, 300, 100], "a stop loses only the last ones");
    drop(client);
}

#[test]
fn the_log_follows_every_step_of_the_wheel_and_its_bar() {
    drop(client());
    let mut journal = long_log();
    journal.add(&Note { weight: Weight::Trouble, text: "Important warning line".into() });
    let mut client = Client::with(Presets { journal, ..Presets::default() });
    client.open(Presets::PANEL).click("log_button");
    let seen = |client: &mut Client<Presets>| format!("{:?}", client.open(Presets::PANEL).on_canvas("log_lines").canvas());
    let listens = |client: &mut Client<Presets>| {
        let turn = std::panic::AssertUnwindSafe(|| _ = client.open(Presets::PANEL).on_canvas("log_lines").turn_wheel((20, 20), 1));
        std::panic::catch_unwind(turn).is_ok()
    };
    assert!(seen(&mut client).contains("Important warning line"));
    assert!(listens(&mut client) && listens(&mut client), "no step of the wheel is lost while the list rests");
    assert!(!seen(&mut client).contains("Important warning line"));
    wait(&mut client, 1);
    assert!(listens(&mut client));
    // Scrollbar at the right edge of the wide 656x356 log canvas reaches Line 0 (full history, not cut at 500).
    client.open(Presets::PANEL).on_canvas("log_lines").drag_canvas([(652, 340), (652, 180), (650, -200)]);
    let first = seen(&mut client);
    assert!(first.contains("Line 0"), "{first}");

    // Filtering to Errors shows only Trouble/Title lines, and Copy writes them to clipboard.
    client.open(Presets::PANEL).click("log_errors_button");
    let errs = seen(&mut client);
    assert!(errs.contains("Important warning line") && !errs.contains("Line 0"), "{errs}");
    client.open(Presets::PANEL).click("log_copy_button");
    assert!(
        client.done().iter().any(|call| call.contains("Clipboard.write") && call.contains("Important warning line")),
        "{:?}",
        client.done()
    );
    client.open(Presets::PANEL).click("log_all_button");
    client.open(Presets::PANEL).click("log_larger_button").click("log_smaller_button");
}

#[test]
fn the_boxes_say_that_a_preset_is_being_read() {
    let seen = |client: &mut Client<Presets>, canvas: &str| format!("{:?}", client.open(Presets::PANEL).on_canvas(canvas).canvas());
    drop(client());
    let mut client = Client::with(Presets { opening: Some("Small".into()), ..Presets::default() });
    assert!(["needs", "preview"].into_iter().all(|canvas| seen(&mut client, canvas).contains("Loading...")));
    assert!(seen(&mut client, "heading").contains("Small"));
    let mut client = with_preset();
    client.open(Presets::PANEL).on_canvas("presets").click_canvas((40, 11));
    wait(&mut client, 10);
    assert!(client.plugin().opening.is_none() && client.plugin().chosen.is_some());
    assert!(["needs", "preview"].into_iter().all(|canvas| !seen(&mut client, canvas).contains("Loading...")));
}

/// Two lamps and a mirror on the same wall, without a floor.
const WALL_ONLY: &str = r#"{"furni": [], "wired": {}, "wallItems": [
    {"className": "wall_lamp", "isRight": true, "along": 10, "depth": -1, "height": 100, "state": 0},
    {"className": "wall_lamp", "isRight": true, "along": 74, "depth": -1, "height": 90, "state": 0},
    {"className": "wall_mirror", "isRight": true, "along": 42, "depth": -1, "height": 100, "state": 0}]}"#;

/// With that preset chosen, and what the player has taken with the pointer.
fn with_a_wall(lent: &[&str]) -> Client<Presets> {
    let mut client = client();
    client.when(|| Pointer.target(), Target::Nothing);
    for class in ["wall_lamp", "wall_mirror"] {
        let known = FurniClass { code: class.into(), name: class.into(), on_wall: true, ..FurniClass::default() };
        client.when(|| Furniture.class_named(class), Some(known.clone()));
    }
    lent.iter().for_each(|class| client.builders_lend(class));
    Storage.write_bytes("Wall.json", WALL_ONLY.as_bytes());
    client.restart();
    arrives(&mut client, Incoming::RoomReady, Vec::new());
    choose_row(&mut client, 0);
    wait(&mut client, 4);
    client
}

fn carried(class: &str) -> Option<Carried> {
    Some(Carried::Furni(FurniClass { code: class.into(), on_wall: true, ..FurniClass::default() }))
}

/// The client only shows what is carried there.
fn goes_over_a_wall(client: &mut Client<Presets>) {
    client.when(|| Inventory.carried(), None);
    client.when(|| Pointer.tile(), None);
    client.when(|| Pointer.target(), Target::Wall);
    client.wait(Duration::from_millis(300));
    client.when(|| Inventory.carried(), carried("wall_lamp"));
}

/// The client is about to tell the hotel where the player hung something. It gives back where it goes in the end.
fn hangs(client: &mut Client<Presets>, offer: i32, place: &str) -> String {
    let body = [numbers(&[-1, offer]), text(""), text(place), vec![0]].concat();
    let packet = client.happens(PacketOut::new(Outgoing::BuildersClubPlaceWallItem, body));
    client.when(|| Inventory.carried(), None);
    packet.read::<(i32, i32, String, String, bool)>().expect("it is still the same message").3
}

/// It appears on the wall, as when the hotel puts it.
fn appears_on_the_wall(client: &mut Client<Presets>, id: i32, class: &str, place: &str) {
    assert!(!arrives(client, Incoming::ItemAdd, [walls::tests::told((id, place, "0")), text("Ana")].concat()));
    let mut furni = client.room_has(class);
    (furni.id, furni.tile) = (FurniId { number: id, on_wall: true }, None);
    client.happens(FurniAdded { furni });
}

#[test]
fn the_player_hangs_the_first_one_and_the_others_follow() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    assert!(!client.did(|| Inventory.place_lent("wall_lamp")) && client.is_open(Presets::PICKER), "it would cover the buttons");
    assert_eq!(hangs(&mut client, 9, ":w=2,0 l=1,1 r"), ":w=2,0 l=1,1 r", "something else of the player");
    goes_over_a_wall(&mut client);
    assert!(client.did(|| Inventory.place_lent("wall_lamp")));
    client.when(|| Pointer.target(), Target::Window);
    client.wait(Duration::from_millis(300));
    assert!(client.did(|| Inventory.stop_placing()) && client.plugin().carrying.is_some());
    goes_over_a_wall(&mut client);
    assert_eq!(hangs(&mut client, 31, ":w=5,0 l=10,40 r"), ":w=5,0 l=10,40 r", "it stays where the player clicks");
    assert!(!client.is_open(Presets::PANEL) && tells_how_far(&mut client));
    appears_on_the_wall(&mut client, 501, "wall_lamp", ":w=5,0 l=10,40 r");
    client.wait(Duration::from_millis(700));
    let second = ":w=7,0 l=10,45 r".to_owned();
    assert!(client.did(|| Outgoing::BuildersClubPlaceWallItem.send((-1, 31, String::new(), second.clone(), false))), "{:?}", client.done());
    appears_on_the_wall(&mut client, 502, "wall_lamp", &second);
    client.wait(Duration::from_millis(700));
    assert!(client.did(|| Inventory.place_lent("wall_mirror")), "the plugin does not know its offer yet");
    assert_eq!(hangs(&mut client, 32, ":w=1,0 l=1,1 r"), ":w=6,0 l=10,40 r", "wherever the player clicks");
    appears_on_the_wall(&mut client, 503, "wall_mirror", ":w=6,0 l=10,40 r");
    wait(&mut client, 3);
    assert_eq!(line(&client), "Furni hung on the walls: 3 of 3.");
    assert_eq!(client.plugin().offers, BTreeMap::from([("wall_lamp".to_owned(), 31), ("wall_mirror".to_owned(), 32)]));
    assert_eq!(hangs(&mut client, 40, ":w=2,0 l=1,1 r"), ":w=2,0 l=1,1 r", "now it is of the player");
    assert_eq!(client.plugin().offers.len(), 2);
}

#[test]
fn a_click_on_the_floor_hangs_them_there() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    client.when(|| Camera.zoom(), Zoom::Normal);
    client.when(|| Camera.is_mirrored(), false);
    let shows = |client: &Client<Presets>, x, class: &str, side, height| {
        client.did(|| Ghost::new(class, (x, 5)).direction(side).opacity(75).height(height).show())
    };
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.wait(Duration::from_millis(300));
    assert!(shows(&client, 3, "wall_lamp*0", Direction::South, 0.084_375), "{:?}", client.done());
    assert!(
        shows(&client, 5, "wall_lamp*0", Direction::South, -0.071_875) && shows(&client, 4, "wall_mirror*0", Direction::South, 0.084_375)
    );
    client.open(Presets::PICKER).click("turn_button");
    assert!(client.plugin().carrying.as_ref().is_some_and(|carrying| carrying.aim.is_turned) && client.plugin().turn == Turn::None);
    client.open(Presets::PICKER).click("turn_button");
    client.click_tile((4, 5));
    assert!(client.plugin().carrying.is_none());
    client.wait(Duration::from_millis(900));
    assert!(client.did(|| Inventory.place_lent("wall_lamp")), "the plugin does not know its offer yet");
    let place = hangs(&mut client, 31, ":w=1,-1 l=1,1 r");
    let (x, y, _) = Hook::read(&place).unwrap().point(0.0);
    assert!((x - y + 2.0).abs() < 0.01 && !place.contains('-'), "it is seen two tiles to the left of the other corner: {place}");
}

#[test]
fn the_arrows_push_them_out_of_the_room() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.when(|| Camera.zoom(), Zoom::Double);
    client.when(|| Camera.is_mirrored(), false);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    let push = |client: &Client<Presets>| (client.plugin().controls.uses_arrows, client.plugin().carrying.as_ref().unwrap().aim.push);
    let tile = |client: &Client<Presets>| client.plugin().carrying.as_ref().unwrap().aim.tile;
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.wait(Duration::from_millis(300));
    client.open(Presets::PICKER).on_canvas("carrier_pad").click_canvas((8, 50));
    assert_eq!(push(&client), (true, (-32, 0)));
    client.open(Presets::PICKER).on_canvas("carrier_pad").drag_canvas([(50, 50), (-180, 60), (-590, 110)]);
    assert_eq!(push(&client), (true, (-352, 30)), "the room is seen twice as large");
    client.when(|| Pointer.tile(), Some(Tile { x: 1, y: 1 }));
    client.wait(Duration::from_millis(300));
    assert_eq!(tile(&client), (4, 5), "they do not follow the pointer any more");
    assert!(client.happens(KeyPress::new(Key::Right, Held::default())).is_cancelled());
    assert_eq!(push(&client), (true, (-320, 30)), "with the keyboard too");
    client.click_tile((2, 3));
    assert_eq!((push(&client), tile(&client)), ((true, (0, 0)), (2, 3)), "a click puts them there and does not build them");
    client.open(Presets::PICKER).click("mouse_button");
    client.wait(Duration::from_millis(300));
    assert_eq!((push(&client), tile(&client)), ((false, (0, 0)), (1, 1)));

    client.open(Presets::PICKER).click("arrows_button").write("steps", "4").on_canvas("carrier_pad").click_canvas((50, 88));
    assert_eq!(push(&client), (true, (0, 64)), "four steps at once");
    client.open(Presets::PICKER).click("higher_button");
    assert_eq!(client.plugin().controls.altitude, "0.4");
    client.open(Presets::PICKER).write("altitude", "2.5");
    client.wait(Duration::from_millis(300));
    assert!(client.happens(Click::new(Target::Nothing, None, Held::default())).is_cancelled());
    assert!(client.plugin().carrying.is_some());
    client.open(Presets::PICKER).click("build_button");
    assert!(client.plugin().carrying.is_none());
    assert_eq!((client.plugin().controls.up(), client.plugin().controls.steps()), (250, 4), "they stay for the next one");
}

#[test]
fn the_button_builds_where_the_arrows_left_them() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    client.open(Presets::PICKER).click("arrows_button").write("altitude", "1.5").click("build_button");
    assert!(!client.did(|| Inventory.place_lent("wall_lamp")) && client.plugin().carrying.is_none());
    assert!(client.plugin().work.is_some() && tells_how_far(&mut client));
}

#[test]
fn on_a_wall_it_goes_as_high_as_it_is_told() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.when(|| Pointer.target(), Target::Wall);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    client.open(Presets::PICKER).write("altitude", "0.5");
    assert_eq!(hangs(&mut client, 31, ":w=5,0 l=10,40 r"), ":w=5,0 l=10,24 r", "half a tile is 16 pixels");
}

#[test]
fn escape_leaves_the_walls_alone() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    wait(&mut client, 2);
    goes_over_a_wall(&mut client);
    assert!(client.plugin().carrying.is_some());
    client.when(|| Inventory.carried(), None);
    wait(&mut client, 2);
    assert!(client.plugin().carrying.is_none() && client.is_open(Presets::PICKER));
    assert_eq!(line(&client), "Furni hung on the walls: 0 of 3.");

    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    client.command("dstop");
    assert!(client.plugin().carrying.is_none() && client.plugin().work.is_none());

    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    assert!(client.happens(KeyPress::new(Key::Escape, Held::default())).is_cancelled(), "also while the client shows nothing");
    assert!(client.plugin().carrying.is_none() && client.plugin().work.is_none());
}

#[test]
fn what_the_player_takes_meanwhile_is_left_alone() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    goes_over_a_wall(&mut client);
    client.wait(Duration::from_millis(300));
    client.when(|| Inventory.carried(), carried("wall_flag"));
    client.wait(Duration::from_millis(300));
    let place = ":w=2,0 l=1,1 r";
    assert_eq!(hangs(&mut client, 9, place), place, "another one was taken over the wall");
    client.when(|| Inventory.carried(), carried("wall_flag"));
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.wait(Duration::from_millis(300));
    assert!(!client.did(|| Inventory.stop_placing()), "it stays with the pointer");
    let click = Click::new(Target::Tile(Tile { x: 4, y: 5 }), Some(Tile { x: 4, y: 5 }), Held::default());
    assert!(!client.happens(click).is_cancelled() && client.plugin().carrying.is_some());
    assert!(client.plugin().offers.is_empty());
    client.when(|| Inventory.carried(), None);
    client.click_tile((4, 5));
    assert!(client.plugin().carrying.is_none(), "and then the plugin goes on");
}

#[test]
fn the_client_may_say_a_little_later_where_it_was_hung() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    goes_over_a_wall(&mut client);
    client.wait(Duration::from_secs(5));
    client.when(|| Inventory.carried(), None);
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    client.wait(Duration::from_millis(400));
    assert!(client.plugin().carrying.is_some(), "it was not given up");
    hangs(&mut client, 9, ":w=2,0 l=1,1 r");
    assert!(client.plugin().carrying.is_none() && client.plugin().offers.contains_key("wall_lamp"));
}

#[test]
fn it_can_hang_over_what_is_on_the_wall() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    let flag = Furni { id: FurniId { number: 7, on_wall: true }, tile: None, ..client.room_has("chair") };
    client.when(|| Pointer.target(), Target::Furni(flag));
    client.wait(Duration::from_millis(300));
    assert!(client.did(|| Inventory.place_lent("wall_lamp")));
}

#[test]
fn closing_the_small_window_leaves_the_walls_alone() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_secs(5));
    assert!(client.plugin().carrying.is_some());
    client.close(Presets::PICKER);
    client.wait(Duration::from_millis(1_500));
    assert!(client.plugin().carrying.is_none() && client.is_open(Presets::PICKER));
    assert_eq!(line(&client), "Furni hung on the walls: 0 of 3.");
}

#[test]
fn after_ten_minutes_the_clicks_are_of_the_player_again() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_secs(590));
    assert!(client.plugin().carrying.is_some());
    client.wait(Duration::from_secs(20));
    assert!(client.plugin().carrying.is_none() && client.plugin().work.is_none());
}

#[test]
fn all_that_is_not_of_the_preset_is_picked_up_after_a_stop() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    client.plugin().work.as_ref().unwrap().job.leave_with((1..=60).map(Order::TakeDown).collect());
    client.command("dstop");
    let left = |client: &Client<Presets>| client.plugin().leaving.len();
    assert!(client.plugin().work.is_none() && (30..60).contains(&left(&client)), "the hotel would not hear them all: {}", left(&client));
    client.wait(Duration::from_secs(8));
    assert_eq!(left(&client), 0);
}

#[test]
fn the_club_is_asked_about_the_walls_too() {
    let mut client = with_a_wall(&["wall_lamp", "wall_mirror"]);
    client.when(|| Hotel.text(CLUB_QUESTION), None);
    client.command("dbuild");
    client.wait(Duration::from_millis(900));
    goes_over_a_wall(&mut client);
    hangs(&mut client, 31, ":w=5,0 l=10,40 r");
    let warning = [numbers(&[1, -1, 31]), text(""), text(":w=5,0 l=10,40 r")].concat();
    assert!(arrives(&mut client, Incoming::BuildersClubPlacementWarning, warning));
    client.say_yes();
    let place = ":w=5,0 l=10,40 r".to_owned();
    assert!(client.did(|| Outgoing::BuildersClubPlaceWallItem.send((-1, 31, String::new(), place, true))));
}

#[test]
fn a_preset_without_walls_or_floor_says_so() {
    let mut client = with_a_wall(&[]);
    client.open(Presets::PANEL).pick("part_menu", "Only the floor");
    client.command("dbuild");
    assert_eq!(line(&client), "This preset has nothing on the floor.");
    let mut client = with_preset();
    client.open(Presets::PANEL).pick("part_menu", "Only walls, by hand");
    client.command("dbuild");
    assert_eq!(line(&client), "This preset has nothing on the walls.");
}

#[test]
fn the_preset_is_turned_while_its_place_is_chosen() {
    let mut client = with_preset();
    let turn = |client: &Client<Presets>| client.plugin().turn;
    let wheel = |client: &mut Client<Presets>, from, to| client.happens(ZoomChange::new(from, to, true)).is_cancelled();
    assert!(!wheel(&mut client, Zoom::ALL[1], Zoom::ALL[2]), "nothing is being chosen: the room is seen closer");
    assert_eq!(turn(&client), Turn::None);

    client.command("dbuild");
    client.open(Presets::PICKER).click("turn_button");
    assert_eq!(turn(&client), Turn::Right);
    assert!(wheel(&mut client, Zoom::ALL[1], Zoom::ALL[2]));
    assert_eq!(turn(&client), Turn::Half);
    assert!(wheel(&mut client, Zoom::ALL[1], Zoom::ALL[0]));
    assert!(wheel(&mut client, Zoom::ALL[1], Zoom::ALL[0]));
    assert_eq!(turn(&client), Turn::None);
    client.open(Presets::PICKER).on_canvas("placer_wheel").turn_wheel((20, 20), -1);
    assert_eq!(turn(&client), Turn::Left);
    assert!(!client.happens(ZoomChange::new(Zoom::ALL[1], Zoom::ALL[2], false)).is_cancelled(), "a button of the client");
    client.click_tile((4, 5));
    client.open(Presets::PICKER).click("build_button");
    wait(&mut client, 1);
    assert!(client.plugin().work.as_ref().is_some_and(Work::is_building));
    client.command("dstop");
    choose_row(&mut client, 0);
    assert_eq!(turn(&client), Turn::None, "each preset begins as it is");
}

#[test]
fn a_turn_is_seen_in_the_room() {
    let mut client = with_preset();
    client.command("dbuild");
    client.when(|| Pointer.tile(), Some(Tile { x: 4, y: 5 }));
    wait(&mut client, 1);
    client.open(Presets::PICKER).click("turn_button");
    wait(&mut client, 1);
    let turned = Ghost::new("lamp", (4, 5)).direction(Direction::South).height(0.0).opacity(65);
    let is_seen = |call: &String| call.contains("change_ghost") && call.contains(&format!("{turned:?}"));
    assert!(client.done().iter().any(is_seen), "{:?}", client.done());
}

#[test]
fn the_furni_to_save_are_clicked_one_by_one() {
    let mut client = client();
    let at = |client: &mut Client<Presets>, class: &str, number: i32, tile: Option<(i32, i32)>| {
        let mut furni = client.room_has(class);
        (furni.id, furni.tile) = (FurniId { number, on_wall: tile.is_none() }, tile.map(Tile::from));
        client.when(|| Furniture.with_id(furni.id), Some(furni.clone()));
        furni
    };
    let (chair, table) = (at(&mut client, "chair", 1, Some((3, 4))), at(&mut client, "table", 2, Some((3, 4))));
    let lamp = at(&mut client, "lamp", 3, None);
    client.when(|| Furniture.near((3, 4), 0), vec![chair.clone(), table.clone()]);
    client.open(Presets::PANEL).write("new_name", "Some").click("furni_button");
    assert!(client.is_open(Presets::PICKER));
    let click = |client: &mut Client<Presets>, furni: &Furni, shift: bool| {
        let held = Held { shift, ..Held::default() };
        assert!(client.happens(Click::new(Target::Furni(furni.clone()), furni.tile, held)).is_cancelled());
        client.plugin().picking.as_ref().unwrap().chosen().iter().map(|id| id.number).collect::<Vec<_>>()
    };
    assert_eq!(click(&mut client, &chair, false), [1]);
    assert_eq!(click(&mut client, &lamp, false), [1, 3]);
    assert_eq!(click(&mut client, &chair, true), [1, 2, 3], "all that is on the tile");
    assert_eq!(click(&mut client, &table, false), [1, 3], "again leaves it out");
    assert!(client.did(|| Things::OneFurni(table.id).clean()));
    client.open(Presets::PICKER).click("save_button");
    assert!(client.plugin().picking.is_none() && client.plugin().work.is_some());
    assert!(client.did(|| Things::OneFurni(lamp.id).clean()), "nothing stays painted");
}

#[test]
fn clipboard_import_and_copy_json_round_trip() {
    let mut client = client();
    client.when(|| Clipboard.read(), Some(SMALL.to_owned()));
    client.open(Presets::PANEL).write("new_name", "ClipRoom").click("import_json_button");
    wait(&mut client, 3);
    assert_eq!(names(&client), ["ClipRoom"]);
    assert_eq!(client.plugin().chosen.as_ref().map(|c| c.name.as_str()), Some("ClipRoom"));

    client.forget();
    client.open(Presets::PANEL).click("copy_json_button");
    wait(&mut client, 3);
    assert!(
        client.done().iter().any(|call| call.starts_with("Clipboard.write(") && call.contains("\\\"className\\\":\\\"chair\\\"")),
        "{:?}",
        client.done()
    );
}

#[test]
fn post_config_panel_and_room_settings_work() {
    let mut client = with_preset();
    client.open(Presets::PANEL).click("config_button");
    assert_eq!(client.plugin().side, Side::Config);
    // Select first item row in Post-Config and toggle Skip.
    client.open(Presets::PANEL).on_canvas("config_lines").click_canvas((40, 10));
    assert_eq!(client.plugin().config_row, Some(0));
    client.open(Presets::PANEL).click("config_skip_button");
    assert_eq!(client.plugin().post_config.get(1), Some(&FurniOverride::Skip));
    client.open(Presets::PANEL).click("config_clear_button");
    assert!(client.plugin().post_config.is_empty());

    // Verify the settings checkboxes & Reload room button (floorplan & room settings are only copied when asked for).
    client.open(Presets::PANEL).click("settings_button");
    client
        .open(Presets::PANEL)
        .toggle("room_furni_checkbox")
        .toggle("room_settings_checkbox")
        .toggle("floorplan_checkbox")
        .toggle("furni_vars_checkbox");
    let s = &client.plugin().settings;
    assert!((s.use_room_furni, s.apply_room_settings, s.apply_floorplan, s.saves_furni_vars) == (true, true, true, false));
    client.open(Presets::PANEL).click("reload_button");
    assert!(client.did(|| Room.reload()));
}

#[test]
fn commands_take_tiles_with_a_comma_and_save_the_whole_room() {
    let mut client = with_preset();
    assert_eq!(parse_tile_arg("0,0"), Some((0, 0)));
    assert_eq!(parse_tile_arg("4 5"), Some((4, 5)));
    assert_eq!(parse_tile_arg("(2, 7)"), Some((2, 7)));
    assert_eq!(parse_tile_arg("bad"), None);

    // `:dbuild 4,5` starts building directly at (4, 5), `:dstop` stops cleanly.
    client.has_furni("chair");
    client.command("dbuild 4,5");
    assert!(client.plugin().work.is_some());
    client.command("dstop");
    assert!(client.plugin().work.is_none());

    // `:dclone` starts building directly at (0, 0) with floorplan & settings enabled.
    client.command("dclone");
    assert!(client.plugin().work.is_some());
    client.command("dstop");
    assert!(client.plugin().work.is_none());

    // `:dsave all MyRoom` starts whole-room capture directly without opening area picker.
    client.command("dsave all MyRoom");
    assert!(client.plugin().picking.is_none() && client.plugin().work.is_some());
    client.command("dstop");
    assert!(client.plugin().work.is_none());
}

#[test]
fn eyes_refreshes_floor_after_floor_height_map_packet() {
    let mut client = with_preset();
    client.has_furni("chair");
    // Starting a build queries `Wish::Floor`, populating `Eyes::room` for the current room ID.
    client.command("dbuild 0,0");
    wait(&mut client, 3);
    assert_eq!(
        client.plugin().eyes.cached_floor().and_then(|floor| floor.height(5, 5)),
        Some(0),
        "initial build caches height 0 at (5, 5); cached={:?}, line={:?}",
        client.plugin().eyes.cached_floor().map(|f| (f.width, f.length, f.height(0, 0), f.height(5, 5))),
        line(&client),
    );
    client.command("dstop");

    // Simulate the room's floorplan changing in the SAME room ID (as after UpdateFloorProperties).
    client.when(|| Room.floor_height(Tile { x: 5, y: 5 }), Some(24.0));
    let body = [vec![0u8], numbers(&[-1]), text("0000000000\r")].concat();
    arrives(&mut client, Incoming::FloorHeightMap, body);
    assert!(
        client.plugin().eyes.cached_floor().is_none(),
        "FloorHeightMap must clear stale Eyes::room cache"
    );

    // Next build re-reads the updated height from the client instead of stale cached tiles.
    client.command("dbuild 0,0");
    wait(&mut client, 3);
    assert_eq!(
        client.plugin().eyes.cached_floor().and_then(|floor| floor.height(5, 5)),
        Some(24),
        "Eyes::floor() must reflect updated floorplan heights after FloorHeightMap"
    );
}

#[test]
fn room_3d_preview_renders_exact_solid_ghosts_zooms_turns_and_cleans_up() {
    let mut client = client();
    for class in ["bc_block_1_recolorable", "conf_invis_control", "room_invisible_tile"] {
        let known = FurniClass { code: class.into(), name: class.into(), width: 1, length: 1, ..FurniClass::default() };
        client.when(|| Furniture.class_named(class), Some(known));
    }
    let json = r#"{
        "furni": [
            {"id": 1, "className": "lamp", "location": {"x": 2, "y": 3, "z": 0.0}, "rotation": 2, "state": "3"},
            {"id": 2, "className": "bc_block_1_recolorable", "location": {"x": 3, "y": 3, "z": 2.5}, "rotation": 4, "state": "0"},
            {"id": 3, "className": "conf_invis_control", "location": {"x": 0, "y": 0, "z": 79.0}, "rotation": 0, "state": "0"},
            {"id": 4, "className": "room_invisible_tile", "location": {"x": 1, "y": 1, "z": 0.0}, "rotation": 0, "state": "0"}
        ],
        "recolorables": [{"furniId": 2, "red": "82", "green": "90", "blue": "100"}],
        "wired": {}
    }"#;
    Storage.write_bytes("Preview3D.json", json.as_bytes());
    client.restart();
    choose_row(&mut client, 0);
    wait(&mut client, 4);
    client.when(|| Camera.zoom(), Zoom::Normal);
    client.when(|| Camera.is_mirrored(), false);
    client.forget();

    // Open 3D preview via the button in the preview panel.
    client.open(Presets::PANEL).click("preview_room_button");
    assert!(client.plugin().room_preview.is_some());
    assert!(!client.is_open(Presets::PANEL) && client.is_open(Presets::PICKER));

    // Current room is hidden locally, camera zooms out to 50%, and solid exact ghosts appear.
    assert!(client.did(|| Scenery.hide_floor()));
    assert!(client.did(|| Scenery.hide_walls()));
    assert!(client.did(|| Scenery.paint(&Things::Furni, &Paint::new().hide())));
    assert!(client.did(|| Scenery.paint(&Things::Me, &Paint::new().hide())));
    assert!(client.did(|| Camera.set_zoom(Zoom::Half)));
    assert!(client.did(|| Ghost::new("lamp", (2, 3)).direction(Direction::East).state(3).height(0.0).show()));
    assert!(
        client.did(|| Ghost::new("bc_block_1_recolorable", (3, 3))
            .direction(Direction::South)
            .state(0)
            .height(2.5)
            .tint(Color::rgb(82, 90, 100))
            .show())
    );
    // Invisible helpers are hidden when conf_invis_control state == 0.
    assert!(!client.done().iter().any(|call| call.contains("conf_invis_control") || call.contains("room_invisible_tile")));

    // Clicking the room while previewing does not walk.
    assert!(client.click_tile((2, 3)).is_cancelled());

    // Zoom + / - and Turn work inside the 3D preview bar.
    client.when(|| Camera.zoom(), Zoom::Half);
    client.forget();
    client.open(Presets::PICKER).click("zoom_in_button");
    assert!(client.did(|| Camera.set_zoom(Zoom::Normal)));

    client.when(|| Camera.zoom(), Zoom::Normal);
    client.forget();
    client.open(Presets::PICKER).click("zoom_out_button");
    assert!(client.did(|| Camera.set_zoom(Zoom::Half)));

    client.forget();
    client.open(Presets::PICKER).click("turn_button");
    assert_eq!(client.plugin().turn, Turn::Right);
    assert!(client.did(|| Scenery.remove_ghosts()));

    // Pressing Escape restores the room scenery, resets camera, and reopens the main panel.
    client.forget();
    assert!(client.happens(KeyPress::new(Key::Escape, Held::default())).is_cancelled());
    assert!(client.plugin().room_preview.is_none());
    assert!(client.is_open(Presets::PANEL) && !client.is_open(Presets::PICKER));
    assert!(client.did(|| Scenery.clean_all()));
    assert!(client.did(|| Camera.reset()));

    // Leaving the room while in 3D preview also cleans up scenery cleanly.
    client.open(Presets::PANEL).click("preview_room_button");
    assert!(client.plugin().room_preview.is_some());
    client.forget();
    client.enter_room("Another room");
    assert!(client.plugin().room_preview.is_none());
    assert!(client.did(|| Scenery.clean_all()));
}

#[test]
fn a_stacking_tile_that_comes_just_after_a_stop_is_picked_up() {
    const TILE: &str = "tile_stackmagic2";
    let stopped = || {
        let mut client = with_preset();
        client.command("dbuild 4 5");
        client.wait(Duration::from_millis(500));
        client.plugin().work.as_ref().unwrap().job.leave_with(vec![Order::PickUpLater { class: TILE, at: (3, 3) }]);
        client.command("dstop");
        client
    };
    let picks = |client: &Client<Presets>| client.done().iter().filter(|done| done.contains("pick_up")).count();
    let mut client = stopped();
    appears(&mut client, "chair", (3, 3));
    appears(&mut client, TILE, (4, 3));
    assert_eq!(picks(&client), 0, "those are not the one that was asked for");
    appears(&mut client, TILE, (3, 3));
    assert_eq!(picks(&client), 1);
    appears(&mut client, TILE, (3, 3));
    assert_eq!(picks(&client), 1, "only one was asked for");

    let mut client = stopped();
    wait(&mut client, 4);
    appears(&mut client, TILE, (3, 3));
    assert_eq!(picks(&client), 0, "the player places that one");
    let mut client = stopped();
    client.command("dbuild 4 5");
    appears(&mut client, TILE, (3, 3));
    assert_eq!(picks(&client), 0, "it is of the next building");
}

#[test]
fn a_stacking_tile_is_picked_up_from_the_floor() {
    let mut client = with_preset();
    let id = client.room_has("tile_stackmagic2").id;
    client.command("dbuild 4 5");
    client.wait(Duration::from_millis(500));
    client.plugin().work.as_ref().unwrap().job.leave_with(vec![Order::PickUp(id.number)]);
    client.command("dstop");
    assert!(client.did(|| Furniture.pick_up(id)) && !id.on_wall);
}
