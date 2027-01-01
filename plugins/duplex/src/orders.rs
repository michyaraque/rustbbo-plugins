//! What the work asks for, done with the calls of the client.

use plugins::prelude::*;

use crate::look::Place;
use crate::script::Order;
use crate::stock::Supply;
use crate::{boards, dialogs, labels, special, variables, walls};

/// The number the wired have for the state of a furni, the same in every room.
const STATE: &str = "-110";
const CENTIMETERS: f32 = 100.0;

/// The whole list of the variables, and not what changed since another one.
const NOTHING_KNOWN: i32 = 0;

pub fn carry_out(order: Order) {
    let tile = |place: Place| Tile { x: place.x, y: place.y };
    match order {
        Order::OpenWired(id) => Outgoing::Open.send(id),
        Order::AskVariables => Outgoing::WiredGetAllVariablesDiffs.send(NOTHING_KNOWN),
        Order::AskVariableHolders(variable_id) => variables::ask_holders(&variable_id),
        Order::SetFurniVariable { furni_id, variable_id, value, create } => {
            variables::set_furni_variable(furni_id, &variable_id, value, create);
        }
        Order::SaveWired(kind, settings) => settings.save(kind),
        Order::OpenDialog(id) => Outgoing::WiredUiGetConfiguration.send(id),
        Order::SaveDialog { id, settings } => dialogs::save(id, &settings),
        Order::SaveLabelText { id, text } => labels::save_text(id, text),
        Order::SaveLabelLook { id, label } => labels::save_look(id, &label),
        Order::SetAreaHide { id, spec, root } => special::send_area_hide(id, &spec, root),
        Order::SetChestPreferences { id, spec } => spec.send_preferences(id),
        Order::SetChestOptions { id, spec } => spec.send_options(id),
        Order::AskLinkConfig(id) => special::send_link_get(id),
        Order::CreateLinkNetwork { id, name } => special::send_link_create(id, &name),
        Order::SaveLinkConfig { id, network_id, receive_local } => special::send_link_save(id, &network_id, receive_local),
        Order::AskRoomSettings(room_id) => Outgoing::GetRoomSettings.send(room_id),
        Order::AskGuestRoom(room_id) => Outgoing::GetGuestRoom.send((room_id, 0i32, 0i32)),
        Order::AskGuildEditInfo(group_id) => Outgoing::GetGuildEditInfo.send(group_id),
        Order::AskGroupDetails(group_id) => Outgoing::GetGroupDetails.send((group_id, false)),
        // The plugin sees to these itself.
        Order::ExpectRoomReload(_) | Order::PickUpLater { .. } => {}
        Order::UpdateFloor { layout, fallback_door } => {
            let _ = layout.send_update(fallback_door);
        }
        Order::SaveRoomSettings { room_id, settings } => settings.send_save(room_id),
        Order::UpdateGuildIdentity { group_id, name, description } => {
            Outgoing::UpdateGuildIdentity.send((group_id, name, description));
        }
        Order::UpdateGuildColors { group_id, color1, color2 } => {
            Outgoing::UpdateGuildColors.send((group_id, color1, color2));
        }
        Order::UpdateGuildBadge { group_id, badge } => {
            Outgoing::UpdateGuildBadge.send((group_id, badge));
        }
        Order::UpdateGuildSettings { group_id, group_type, rights } => {
            Outgoing::UpdateGuildSettings.send((group_id, group_type, rights));
        }
        Order::PlaceOwned { item, place } => Inventory.place_looking(item, tile(place), place.looks_to()),
        Order::PlaceLent { class, place, colour } => {
            let color = colour.map(|[red, green, blue]| Color::rgb(red, green, blue));
            let look = FurniLook { direction: Some(place.looks_to()), state: None, color };
            Inventory.place_lent_at(&class, Tile { x: boards::marked(&class, place.x), y: place.y }, look);
        }
        // `Furniture.move_to` leaves out what the client would not let the player do by hand.
        Order::Move { id, place } => Outgoing::MoveObject.send((id, place.x, place.y, place.direction)),
        Order::Raise { id, centimeters } => Furniture.set_stack_height(id.into(), centimeters as f32 / CENTIMETERS),
        Order::Use(id) => Furniture.use_it(id.into()),
        Order::SetState { id, state } => Wired.set_value(WiredOwner::Furni(id.into()), STATE, state),
        Order::Paint { id, colour: [red, green, blue] } => Furniture.recolor(id.into(), Color::rgb(red, green, blue)),
        Order::SetBackground { id, values } => {
            let values: Vec<String> = values.into_iter().flat_map(|(key, value)| [key, value]).collect();
            Outgoing::SetObjectData.send((id, values));
        }
        Order::HangOwned { item, hook } => walls::hang_yours(item, hook),
        Order::HangLent { offer, hook } => walls::hang_lent(offer, hook),
        Order::MoveOnWall { id, hook } => walls::move_to(id, hook),
        Order::UseOnWall(id) => walls::use_it(id),
        Order::TakeDown(number) => Furniture.pick_up(FurniId { number, on_wall: true }),
        Order::PickUp(id) => Furniture.pick_up(id.into()),
        Order::Carry(carry) => match carry.what.from {
            Supply::Owned(item) => Inventory.place(item),
            Supply::Lent => Inventory.place_lent(&carry.what.class),
        },
        Order::LeaveCarried => Inventory.stop_placing(),
    }
}
