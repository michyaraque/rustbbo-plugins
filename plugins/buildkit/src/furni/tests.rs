use plugins::testing::Client;

use super::*;
use crate::BuildKit;

fn variable(name: &str, holder: Holder) -> WiredVariable {
    WiredVariable { name: name.into(), holder, has_value: true }
}

fn client(names: &[&str]) -> (Client<BuildKit>, Furni) {
    let mut client = Client::with(BuildKit::default());
    let furni = Furni { tile: Some((3, 7).into()), height: 1.5, direction: Direction::East, state: 5, ..client.room_has("throne") };
    client.when(|| Wired.variables(), names.iter().map(|name| variable(name, Holder::Furni)).collect());
    (client, furni)
}

#[test]
fn everybody_sees_the_numbers_and_only_who_edits_the_wired_has_buttons() {
    let (mut client, furni) = client(&["@position.x"]);
    let mut info = client.open_on(FurniInfo::INFO, &furni);
    assert!(info.shows(&furni.id.to_string()) && info.shows("1.50"), "{}", info.story());
    drop(info);
    client.room_is_mine();
    assert_eq!(client.open_on(FurniInfo::INFO, &furni).value("X"), "3");
}

#[test]
fn a_number_is_written() {
    let (mut client, furni) = client(&["@position.x", "@position.y", "@state"]);
    client.room_is_mine();
    client.wired_value(&furni, "@state", 5);
    let mut info = client.open_on(FurniInfo::INFO, &furni);
    assert_eq!((info.value("X"), info.value("Height")), ("3".into(), "1.50".into()));
    info.number("X", 9).number("Y", 400).number("Height", 2.25).number("Rotation", 0).number("State", 12);
    info.number("X", 3);
    drop(info);
    assert!(client.did(|| furni.set_wired_value("@position.x", 9)));
    assert!(client.did(|| furni.set_wired_value("@position.y", 11)), "it stays in the room");
    assert!(client.did(|| furni.set_wired_value("-123", 225)));
    assert!(client.did(|| furni.set_wired_value("-122", 0)));
    assert!(client.did(|| furni.set_wired_value("@state", 12)));
    assert_eq!(client.done().iter().filter(|done| done.starts_with("Wired.set_value")).count(), 5);
}

#[test]
fn what_cannot_be_changed_is_only_read() {
    let (mut client, furni) = client(&[]);
    client.room_is_mine();
    client.happens(WiredVariables { variables: Vec::new() });
    let mut info = client.open_on(FurniInfo::INFO, &furni);
    assert!(info.shows("3") && info.shows("5") && info.shows(&furni.id.to_string()));
    assert_eq!(info.value("Rotation"), "2");
}

#[test]
fn the_state_is_the_one_of_the_wired_and_not_what_the_furni_draws() {
    let (mut client, furni) = client(&["@state"]);
    client.room_is_mine();
    client.happens(WiredVariables { variables: vec![variable("@state", Holder::Furni)] });
    assert!(!client.open_on(FurniInfo::INFO, &furni).is_enabled("State"), "the hotel has not said it");
    assert!(client.did(|| furni.ask_wired_values()));
    client.wired_value(&furni, "@state", 0);
    client.forget();
    let mut info = client.open_on(FurniInfo::INFO, &furni);
    assert_eq!((info.is_enabled("State"), info.value("State")), (true, "0".into()));
    info.number("State", 5);
    drop(info);
    assert!(client.did(|| furni.set_wired_value("@state", 5)), "it draws the number five, and its state is another");
    client.open_on(FurniInfo::INFO, &furni);
    assert!(client.did(|| furni.ask_wired_values()), "it looks at how it ended");
}

#[test]
fn it_asks_again_when_the_player_gets_rights() {
    let (mut client, furni) = client(&["@state"]);
    client.open_on(FurniInfo::INFO, &furni);
    client.forget();
    client.open_on(FurniInfo::INFO, &furni);
    assert!(!client.did(|| furni.ask_wired_values()));
    client.room_is_mine();
    client.open_on(FurniInfo::INFO, &furni);
    assert!(client.did(|| Wired.ask_variables()) && client.did(|| furni.ask_wired_values()));
}

#[test]
fn a_furni_without_a_state_only_shows_what_it_draws() {
    let (mut client, furni) = client(&["@state"]);
    client.room_is_mine();
    client.happens(WiredVariables { variables: vec![variable("@state", Holder::Furni)] });
    client.open_on(FurniInfo::INFO, &furni);
    client.happens(WiredValues { owner: (&furni).into(), values: Vec::new() });
    assert!(client.open_on(FurniInfo::INFO, &furni).shows("5"));
}

#[test]
fn a_variable_of_the_users_is_not_the_one_of_the_furni() {
    assert_eq!(Trait::State.variable(&[variable("@state", Holder::User)]), None);
    assert_eq!(Trait::X.variable(&[variable("@position.x", Holder::Furni)]), Some("@position.x"));
}

#[test]
fn a_furni_turns_to_the_next_side_it_has() {
    let (_client, furni) = client(&[]);
    let turned = |direction, number| Trait::Rotation.written(&Furni { direction, ..furni.clone() }, number);
    assert_eq!((turned(Direction::North, 1.0), turned(Direction::East, 1.0)), (Some(1), Some(0)));
    assert_eq!((turned(Direction::East, 3.0), turned(Direction::North, -1.0)), (Some(0), Some(1)), "it goes around");
}

#[test]
fn the_numbers_keep_their_place_until_the_hotel_answers() {
    let (mut client, furni) = client(&[]);
    client.room_is_mine();
    let mut info = client.open_on(FurniInfo::INFO, &furni);
    assert!(!info.is_enabled("X") && info.is_enabled("Height") && info.value("State") == "5");
    drop(info);
    client.happens(WiredVariables { variables: vec![variable("@position.x", Holder::Furni)] });
    let mut info = client.open_on(FurniInfo::INFO, &furni);
    assert!(info.shows("5"), "the room has no variable for the state");
}

#[test]
fn the_id_is_copied_with_a_click() {
    let (mut client, furni) = client(&[]);
    client.open_on(FurniInfo::INFO, &furni).click(&furni.id.to_string());
    assert!(client.did(|| Clipboard.write(furni.id)));
}
