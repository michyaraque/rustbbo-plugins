use plugins::testing::Client;

use plugins::ui::SlotPicture;

use super::*;
use crate::BuildKit;

fn shown(class: &str) -> Option<SlotPicture> {
    Some(SlotPicture::Furni(class.into()))
}

fn with_a_throne() -> Client<BuildKit> {
    let mut client = Client::with(BuildKit::default());
    client.has_furni("throne");
    client.has_furni("throne");
    let throne = client.room_has("throne").class;
    client.open(QuickBar::BAR).drop_on_slot(1, Carried::Furni(throne));
    client
}

#[test]
fn a_slot_takes_what_is_left_on_it_and_places_it_one_after_another() {
    let mut client = with_a_throne();
    let mut bar = client.open(QuickBar::BAR);
    assert_eq!((bar.slot(1).picture, bar.slot(1).count, bar.slot(1).is_active), (shown("throne"), Some(2), false));
    bar.click_slot(1);
    assert!(bar.slot(1).is_active && bar.shows("throne - Esc to stop"));
    drop(bar);
    assert!(client.did(|| Inventory.place_many("throne")));
    client.press_with(Modifier::Alt, Key::Digit1);
    assert!(client.did(|| Inventory.stop_placing()));
    assert!(!client.open(QuickBar::BAR).slot(1).is_active);
    client.open(QuickBar::BAR).click_slot(1);
    assert!(client.open(QuickBar::BAR).slot(1).is_active);
    Inventory.stop_placing();
    assert!(!client.open(QuickBar::BAR).slot(1).is_active, "at once");
}

#[test]
fn the_bar_is_hidden_and_shown_with_a_key() {
    let mut client = with_a_throne();
    client.open(QuickBar::BAR).click_slot(1);
    client.press_with(Modifier::Alt, Key::Digit0);
    assert!(!client.plugin().bar.is_shown);
    assert!(client.did(|| Inventory.stop_placing()));
    client.forget();
    client.press_with(Modifier::Alt, Key::Digit1);
    assert!(!client.did(|| Inventory.place_many("throne")), "it is off");
    client.press_with(Modifier::Alt, Key::Digit0);
    assert!(client.plugin().bar.is_shown);
}

#[test]
fn a_painted_block_keeps_its_colour() {
    let mut client = with_a_throne();
    let green = Some(Color::rgb(146, 209, 61));
    client.builders_lend("block");
    let block = Carried::Lent { class: client.room_has("block").class, color: green };
    let mut bar = client.open(QuickBar::BAR);
    bar.drop_on_slot(2, block);
    assert_eq!(bar.slot(2).color, green);
    bar.click_slot(2);
    drop(bar);
    assert!(client.did(|| Furniture.carry_like(FurniLook { color: green, ..FurniLook::default() })));
}

#[test]
fn a_furni_of_the_bar_is_turned_with_the_right_button() {
    let mut client = with_a_throne();
    client.when(|| Furniture.states("throne"), vec![0, 1]);
    client.room_is_mine();
    client.when(|| Wired.variables(), Vec::new());
    client.open(QuickBar::BAR).right_click_slot(1);
    client.open(QuickBar::BAR).row("throne").click("right.png");
    client.open(QuickBar::BAR).click_slot(102);
    assert!(client.open(QuickBar::BAR).slot(102).is_active);
    let look = FurniLook { direction: Some(Direction::East), state: Some(1), color: None };
    client.open(QuickBar::BAR).click_slot(1);
    assert!(client.did(|| Furniture.carry_like(look)) && client.did(|| Wired.ask_variables()));
    let throne = placed(&mut client, "throne");
    assert!(!client.did(|| throne.set_wired_value("@state", 1)), "the hotel has not said the variables of the room");
    let variables = vec![WiredVariable { name: "@state".into(), holder: Holder::Furni, has_value: true }];
    client.when(|| Wired.variables(), variables.clone());
    client.happens(WiredVariables { variables });
    assert!(client.did(|| throne.set_wired_value("@state", 1)), "it waited for them");
    let other = placed(&mut client, "throne");
    client.forget();
    client.wait(SECOND_LOOK);
    assert!(client.did(|| other.set_wired_value("@state", 1)), "the hotel has not changed it");
    client.forget();
    client.wait(SECOND_LOOK);
    assert!(!client.did(|| other.set_wired_value("@state", 1)), "it does not insist for ever");
}

fn with_the_states_of_a_throne() -> Client<BuildKit> {
    let mut client = with_a_throne();
    client.when(|| Furniture.states("throne"), vec![0, 1]);
    client.room_is_mine();
    client.builders_lend("throne");
    let variables = vec![WiredVariable { name: "@state".into(), holder: Holder::Furni, has_value: true }];
    client.when(|| Wired.variables(), variables);
    client.open(QuickBar::BAR).right_click_slot(1);
    client
}

#[test]
fn what_is_placed_without_the_bar_keeps_its_own_state() {
    let mut client = with_the_states_of_a_throne();
    client.open(QuickBar::BAR).click_slot(102);
    client.open(QuickBar::BAR).click_slot(1);
    _ = client.open(QuickBar::BAR).slot(1);
    let throne = placed(&mut client, "throne");
    assert!(client.did(|| throne.set_wired_value("@state", 1)));
    client.forget();
    Inventory.stop_placing();
    _ = client.open(QuickBar::BAR).slot(1);
    Inventory.place_many_lent("throne");
    let other = placed(&mut client, "throne");
    assert!(!client.did(|| other.set_wired_value("@state", 1)), "it was not taken from the bar");
}

#[test]
fn a_state_is_dragged_from_the_menu_to_the_room() {
    let mut client = with_the_states_of_a_throne();
    let lent = Carried::Lent { class: client.room_has("throne").class, color: None };
    client.open(QuickBar::BAR).drop_on_slot(1, lent).pull_slot(102);
    assert!(client.did(|| Inventory.place_lent("throne")));
    assert!(client.did(|| Furniture.carry_like(FurniLook { state: Some(1), ..FurniLook::default() })));
    assert!(client.open(QuickBar::BAR).slot(101).is_active, "the one of the slot is still the same");
    let throne = placed(&mut client, "throne");
    assert!(client.did(|| throne.set_wired_value("@state", 1)));
}

#[test]
fn a_state_is_dragged_from_the_menu_to_another_slot() {
    let mut client = with_the_states_of_a_throne();
    client.open(QuickBar::BAR).move_slot(102, 3);
    assert_eq!(client.open(QuickBar::BAR).slot(3).picture, shown("throne"));
    client.open(QuickBar::BAR).click_slot(3);
    assert!(client.did(|| Furniture.carry_like(FurniLook { state: Some(1), ..FurniLook::default() })));
}

#[test]
fn slots_are_ordered_and_emptied() {
    let mut client = with_a_throne();
    let mut bar = client.open(QuickBar::BAR);
    bar.move_slot(1, 5);
    assert_eq!((bar.slot(1).picture, bar.slot(5).picture), (None, shown("throne")));
    bar.right_click_slot(5);
    bar.click("Take off");
    assert_eq!(bar.slot(5).picture, None);
    assert!(!bar.shows("Take off"));
}

#[test]
fn a_group_has_its_own_furni_and_name_and_opens_with_its_tab() {
    let mut client = with_a_throne();
    client.open(QuickBar::BAR).write("Group 1", "Walls");
    let mut bar = client.open(QuickBar::BAR);
    assert_eq!(bar.value("Group 1"), "Walls");
    bar.click("plus.png");
    assert!(bar.shows("Walls") && bar.shows("Group 2") && bar.slot(1).picture.is_none());
    bar.click("Walls");
    assert_eq!(bar.slot(1).picture, shown("throne"));
    bar.right_click("Group 2");
    assert!(bar.shows("Delete the group") && bar.slot(1).picture.is_none(), "it opens with its menu");
}

#[test]
fn a_group_is_moved_with_its_menu_and_takes_its_furni() {
    let mut client = with_a_throne();
    let mut bar = client.open(QuickBar::BAR);
    assert!(!bar.right_click("Group 1").shows("Move the group"), "there is only one");
    drop(bar);
    client.open(QuickBar::BAR).write("Group 1", "Walls");
    client.open(QuickBar::BAR).click("plus.png").click("plus.png");
    client.open(QuickBar::BAR).right_click("Walls").click("right.png").click("right.png");
    assert_eq!(client.plugin().bar.pages.open(), 2);
    let mut bar = client.open(QuickBar::BAR);
    assert!(bar.shows("Move the group") && bar.slot(1).picture == shown("throne"), "the menu is still open");
}

#[test]
fn a_group_is_expanded_with_a_second_row() {
    let mut client = with_a_throne();
    let mut bar = client.open(QuickBar::BAR);
    assert!(!bar.shows("18"));
    bar.click("expand.png").move_slot(1, 18);
    assert_eq!((bar.slot(1).picture, bar.slot(18).picture), (None, shown("throne")));
    bar.click("collapse.png");
    assert!(!bar.shows("18"));
    bar.click("expand.png");
    assert_eq!(bar.slot(18).picture, shown("throne"), "it was only hidden");
}

#[test]
fn the_furni_of_the_room_and_of_the_inventory_are_added() {
    let mut client = with_a_throne();
    let lamp = client.room_has("lamp");
    client.choose("Add to the bar", &lamp);
    let mut bar = client.open(QuickBar::BAR);
    assert_eq!((bar.slot(2).picture, bar.slot(2).count), (shown("lamp"), Some(0)));
    bar.click_slot(3);
    drop(bar);
    client.open(QuickBar::CHOOSER).click_slot(1);
    assert_eq!(client.open(QuickBar::BAR).slot(3).picture, shown("throne"));
}

#[test]
fn the_furni_of_the_builders_club_have_no_number() {
    let mut client = with_a_throne();
    let sofa = Carried::Lent { class: client.room_has("sofa").class, color: None };
    client.builders_lend("sofa");
    let mut bar = client.open(QuickBar::BAR);
    bar.drop_on_slot(2, sofa).click_slot(2);
    assert!(bar.slot(2).mark.is_some() && bar.slot(2).count.is_none() && bar.slot(2).is_active);
    drop(bar);
    assert!(client.did(|| Inventory.place_many_lent("sofa")));
    client.open(QuickBar::BAR).pull_slot(2);
    assert!(client.did(|| Inventory.place_lent("sofa")));
}

#[test]
fn there_are_up_to_nine_groups() {
    let mut client = with_a_throne();
    let mut bar = client.open(QuickBar::BAR);
    for group in 2..=9 {
        bar.click("plus.png");
        assert!(bar.shows(&format!("Group {group}")));
    }
    assert!(!bar.shows("plus.png"));
}

#[test]
fn the_furni_of_the_builders_club_are_found_by_their_name() {
    let mut client = with_a_throne();
    client.builders_lend("sofa");
    client.open(QuickBar::BAR).click_slot(4);
    client.open(QuickBar::CHOOSER).tab("Builders Club").click_slot(1);
    let mut bar = client.open(QuickBar::BAR);
    assert_eq!((bar.slot(4).picture, bar.slot(4).mark.is_some()), (shown("sofa"), true));
}

#[test]
fn the_menu_of_a_furni_has_the_bar_only_when_the_player_wants() {
    let mut client = with_a_throne();
    let lamp = client.room_has("lamp");
    assert_eq!(client.menu_of(&lamp), ["Add to the bar"]);
    client.open(QuickBar::BAR).click("add_on.png");
    assert!(client.menu_of(&lamp).is_empty());
}

#[test]
fn the_ruler_says_how_high_the_furni_under_the_pointer_is() {
    let mut client = with_a_throne();
    let furni = Furni { tile: Some((4, 7).into()), height: 2.25, ..client.room_has("throne") };
    let spot = CarriedSpot { class: furni.class.clone(), tile: (4, 7).into(), direction: Direction::North, height: 1.5, fits: true };
    client.when(|| Furniture.under_pointer(), Some(furni));
    client.when(|| Camera.zoom(), Zoom::Double);
    client.when(|| Camera.is_mirrored(), false);
    assert!(!client.draws("2.25"));
    client.open(QuickBar::BAR).click("measure.png");
    assert!(client.draws("2.25"));
    client.when(|| Furniture.carried_spot(), Some(spot));
    assert!(!client.draws("2.25"), "nothing is in the way of what is being placed");
    client.when(|| Furniture.carried_spot(), None::<CarriedSpot>);
    client.press_with(Modifier::Alt, Key::R);
    assert!(!client.draws("2.25"));
}

#[test]
fn a_page_is_emptied_with_the_right_button_and_can_come_back() {
    let mut client = with_a_throne();
    assert!(!client.open(QuickBar::BAR).shows("Empty the group"), "it is hidden");
    client.open(QuickBar::BAR).right_click("Group 1").click("Empty the group");
    assert_eq!(client.open(QuickBar::BAR).slot(1).picture, None);
    assert!(!client.open(QuickBar::BAR).shows("Empty the group"), "it closes");
    client.open(QuickBar::BAR).right_click("Group 1");
    assert!(!client.open(QuickBar::BAR).shows("Empty the group"), "only what can be done is offered");
    client.open(QuickBar::BAR).click("Undo");
    assert_eq!(client.open(QuickBar::BAR).slot(1).picture, shown("throne"));
    client.open(QuickBar::BAR).right_click("Group 1").click("Delete the group");
    assert_eq!(client.open(QuickBar::BAR).slot(1).picture, None);
}

#[test]
fn a_furni_is_not_taken_until_the_inventory_is_here() {
    let mut client = Client::with(BuildKit::default());
    let class = client.room_has("throne").class;
    client.open(QuickBar::BAR).drop_on_slot(1, Carried::Furni(class));
    client.when(|| Inventory.is_loaded(Belongings::Furni), false);
    client.open(QuickBar::BAR).click_slot(1);
    assert!(client.did(|| Notifications.show("Your inventory is still loading")));
    assert!(!client.did(|| Inventory.place_many("throne")));
}

fn placed(client: &mut Client<BuildKit>, class: &str) -> Furni {
    let furni = Furni { tile: Some((3, 7).into()), height: 0.0, ..client.room_has(class) };
    client.happens(PlaceFurni::new(Some(furni.class.clone()), furni.tile, Direction::North));
    client.happens(FurniAdded { furni: furni.clone() });
    furni
}

#[test]
fn what_the_player_places_or_moves_gets_the_fixed_height() {
    let mut client = with_a_throne();
    let furni = Furni { tile: Some((3, 7).into()), height: 1.5, ..client.room_has("throne") };
    client.when(|| Furniture.selected(), Some(furni.clone()));
    client.room_is_mine();
    client.open(QuickBar::BAR).click("z.png");
    assert!(client.did(|| Furniture.carry_at(Some(1.5))));
    let lamp = placed(&mut client, "lamp");
    assert!(client.did(|| lamp.set_wired_value("-123", 150)));
    client.press_with(Modifier::Alt, Key::Up);
    client.happens(MoveFurni::new(lamp.clone(), (4, 7), Direction::North));
    client.happens(FurniMoved { furni: lamp.clone(), from: lamp.tile });
    assert!(client.did(|| lamp.set_wired_value("-123", 160)));
    client.forget();
    client.happens(FurniAdded { furni: lamp.clone() });
    client.happens(FurniMoved { furni: lamp.clone(), from: None });
    assert!(!client.did(|| lamp.set_wired_value("-123", 160)), "somebody else did it");
    client.open(QuickBar::BAR).click("z_fixed.png");
    assert!(client.did(|| Furniture.carry_at(None)));
    let sofa = placed(&mut client, "sofa");
    assert!(!client.did(|| sofa.set_wired_value("-123", 160)), "it is free again");
}

#[test]
fn the_height_is_only_fixed_where_it_can_be_changed() {
    let mut client = with_a_throne();
    let furni = Furni { tile: Some((3, 7).into()), height: 1.5, ..client.room_has("throne") };
    client.when(|| Furniture.selected(), Some(furni.clone()));
    client.press_with(Modifier::Alt, Key::H);
    assert!(!client.did(|| Furniture.carry_at(Some(1.5))));
}

#[test]
fn a_height_is_written_without_any_furni() {
    let mut client = with_a_throne();
    client.room_is_mine();
    let mut bar = client.open(QuickBar::BAR);
    bar.click("z.png").number("Height", 3.8);
    drop(bar);
    assert!(client.did(|| Furniture.carry_at(Some(3.8))));
    client.open(QuickBar::BAR).click("z_fixed.png").click("z.png");
    assert_eq!(client.open(QuickBar::BAR).value("Height"), "3.80", "it begins with the last one");
}
