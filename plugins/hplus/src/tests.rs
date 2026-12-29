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
            assert!(client.did(|| Hotel.reset_external_variable(name)));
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
fn click_through_toggles_the_native_client_setting() {
    let mut client = client();
    client.command("playing");
    assert_eq!(
        count_calls(&client, "Client.set(ClickThroughAvatars, true)"),
        1
    );
    client.command("playing");
    assert_eq!(
        count_calls(&client, "Client.set(ClickThroughAvatars, false)"),
        1
    );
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
fn friend_names_are_shown_by_default_and_hidden_by_friendhl_or_playing() {
    let mut client = client();
    let first = client.enters(User {
        name: "Rin".into(),
        is_friend: true,
        ..User::default()
    });
    assert!(client.draws(&first.name));

    client.command("friendhl");
    client.drawn();
    assert!(client.did(|| Scenery.show_name(&Things::Friends, NameTag::Friend, false)));
    assert!(!client.draws(&first.name));
    client.command("friendhl");
    client.drawn();
    assert!(client.did(|| Scenery.show_name(&Things::Friends, NameTag::Friend, true)));
    assert!(client.draws(&first.name));

    client.command("playing");
    client.drawn();
    assert!(!client.draws(&first.name));
    assert!(client.did(|| Scenery.show_name(&Things::Friends, NameTag::Friend, false)));
    assert!(client.did(|| Scenery.show_name(&Things::Users, NameTag::Hover, false)));
    assert!(client.did(|| Scenery.show_name(&Things::Friends, NameTag::Hover, false)));
    assert!(client.did(|| Scenery.show_name(&Things::Bots, NameTag::Hover, false)));
    assert!(client.did(|| Scenery.show_name(&Things::Pets, NameTag::Hover, false)));
    assert!(client.did(|| Scenery.show_name(&Things::Me, NameTag::Hover, false)));
    assert!(client.did(|| Scenery.cursor(&Things::Users, Cursor::Arrow)));
    assert!(client.did(|| Scenery.cursor(&Things::Me, Cursor::Arrow)));
    assert!(client.did(|| Scenery.cursor(&Things::Friends, Cursor::Arrow)));
    assert!(client.did(|| Scenery.cursor(&Things::Bots, Cursor::Arrow)));
    assert!(client.did(|| Scenery.cursor(&Things::Pets, Cursor::Arrow)));
    assert!(client.did(|| Scenery.cursor(&Things::Furni, Cursor::Arrow)));
    assert!(client.did(|| Scenery.cursor(&Things::Adverts, Cursor::Arrow)));

    client.command("playing");
    client.drawn();
    assert!(client.did(|| Scenery.show_name(&Things::Friends, NameTag::Friend, true)));
    assert!(client.did(|| Scenery.show_name(&Things::Users, NameTag::Hover, true)));
    assert!(client.did(|| Scenery.show_name(&Things::Friends, NameTag::Hover, true)));
    assert!(client.did(|| Scenery.show_name(&Things::Bots, NameTag::Hover, true)));
    assert!(client.did(|| Scenery.show_name(&Things::Pets, NameTag::Hover, true)));
    assert!(client.did(|| Scenery.show_name(&Things::Me, NameTag::Hover, true)));
    assert!(client.did(|| Scenery.cursor(&Things::Me, Cursor::Usual)));
    assert!(client.did(|| Scenery.cursor(&Things::Friends, Cursor::Usual)));
    assert!(client.did(|| Scenery.cursor(&Things::Bots, Cursor::Usual)));
    assert!(client.did(|| Scenery.cursor(&Things::Furni, Cursor::Usual)));
    assert!(client.did(|| Scenery.cursor(&Things::Adverts, Cursor::Usual)));
    assert!(client.did(|| Scenery.cursor(&Things::Users, Cursor::Usual)));
    assert!(client.did(|| Scenery.cursor(&Things::Pets, Cursor::Usual)));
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
    client.command("uselook pip");
    assert!(client.did(|| Me.wear(&look)));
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
            Notifications.alert("HPlus", "The clipboard does not contain a shared look")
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
fn chooser_restriction_updates_while_open_and_wcublock_remains_independent() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    assert!(
        window.tab("Room").shows(
            "Block wired clicks when the user chooser is open but the room owner disabled it"
        )
    );
    drop(window);

    client.command("chooser");
    let initial = client.happens(PacketOut::new(Outgoing::WiredClickUser, Vec::new()));
    assert!(initial.is_cancelled());

    let mut config = PacketIn::new(Incoming::ConfigurationItemStates, Vec::new());
    config.write((false, false));
    client.happens(config);
    let allowed = client.happens(PacketOut::new(Outgoing::WiredClickUser, Vec::new()));
    assert!(!allowed.is_cancelled());

    let mut config = PacketIn::new(Incoming::ConfigurationItemStates, Vec::new());
    config.write((false, true));
    client.happens(config);
    let blocked = client.happens(PacketOut::new(Outgoing::WiredClickUser, Vec::new()));
    assert!(blocked.is_cancelled());

    let mut config = PacketIn::new(Incoming::ConfigurationItemStates, Vec::new());
    config.write((false, false));
    client.happens(config);
    client.command("wcublock");
    let explicit_block = client.happens(PacketOut::new(Outgoing::WiredClickUser, Vec::new()));
    assert!(explicit_block.is_cancelled());
}

#[test]
fn chooser_state_received_before_room_entered_is_kept() {
    let mut client = client();
    let mut config = PacketIn::new(Incoming::ConfigurationItemStates, Vec::new());
    config.write((false, false));
    client.happens(config);
    client.happens(RoomEntered {
        room: RoomInfo::default(),
        was_here: false,
    });

    client.command("chooser");
    let allowed = client.happens(PacketOut::new(Outgoing::WiredClickUser, Vec::new()));
    assert!(!allowed.is_cancelled());
}

#[test]
fn clickuser_command_targets_the_requested_user() {
    let mut client = client();
    let user = client.enters("Pip");
    client.command("wcublock");
    let mut config = PacketIn::new(Incoming::ConfigurationItemStates, Vec::new());
    config.write((false, true));
    client.happens(config);
    client.command("chooser");

    client.command("clickuser Pip");

    assert!(client.did(|| Avatar.click(user.index)));
    let mut manual_click = PacketOut::new(Outgoing::WiredClickUser, Vec::new());
    manual_click.write(user.index);
    let manual_click = client.happens(manual_click);
    assert!(!manual_click.is_cancelled());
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
fn a_friend_who_comes_in_has_their_name_for_a_while() {
    let mut client = client();
    client.has_friend("Lou");
    client.enters("Lou");
    assert!(client.draws("Lou"));
    client.command("friendhl");
    assert!(!client.draws("Lou"));
    client.wait(Duration::from_secs(7));
    assert!(client.drawn().is_empty());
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
fn the_room_arrival_sound_can_be_selected() {
    let mut client = client();
    let mut window = client.open(Toolbox::PANEL);
    window.tab("Room").pick("Sound", "Camera shutter");
    assert!(client.did(|| Sound::CameraShutter.play()));
}
