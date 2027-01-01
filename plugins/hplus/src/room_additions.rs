use plugins::prelude::*;

use crate::area::{Area, Named};

const FAKE_ID: i32 = 1_999_999_900;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Addition {
    class: &'static str,
    x: i32,
    y: i32,
    z: f64,
    direction: i32,
    data: AdditionData,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AdditionData {
    State,
    Background {
        offset_x: &'static str,
        offset_y: &'static str,
        offset_z: &'static str,
        url: &'static str,
    },
}

const HALL_ADDITIONS: [Addition; 3] = [
    Addition {
        class: "room_wl15_teleblock",
        x: 9,
        y: 14,
        z: 0.0,
        direction: 90,
        data: AdditionData::State,
    },
    Addition {
        class: "room_wl15_teleblock",
        x: 9,
        y: 15,
        z: 0.0,
        direction: 90,
        data: AdditionData::State,
    },
    Addition {
        class: "ads_background",
        x: 9,
        y: 16,
        z: 0.0,
        direction: 0,
        data: AdditionData::Background {
            offset_x: "-3",
            offset_y: "-41",
            offset_z: "666",
            url: "https://github.com/LilithRainbows/HabboExperiments/releases/download/latest/hall2_b_pizza_addon.png",
        },
    },
];

const PIZZA_PLACE_ADDITIONS: [Addition; 2] = [
    Addition {
        class: "room_wl15_teleblock",
        x: 8,
        y: 41,
        z: 2.0,
        direction: 0,
        data: AdditionData::State,
    },
    Addition {
        class: "ads_background",
        x: 15,
        y: 53,
        z: 4.0,
        direction: 0,
        data: AdditionData::Background {
            offset_x: "13",
            offset_y: "3",
            offset_z: "9892",
            url: "https://github.com/LilithRainbows/HabboExperiments/releases/download/latest/PizzaPlaceMpu.png",
        },
    },
];

#[part]
pub struct RoomAdditions {
    spoofed: Spoofed,
    #[skip]
    last_room: Option<(HotelName, i32)>,
    #[skip]
    current_room: Option<(HotelName, i32)>,
    #[skip]
    pending_destination: Option<i32>,
    #[skip]
    applied_spoofed: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spoofed(bool);

impl Default for Spoofed {
    fn default() -> Self {
        Self(true)
    }
}

impl plugins::serde::Serialize for Spoofed {
    fn serialize<S: plugins::serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(self.0)
    }
}

impl<'de> plugins::serde::Deserialize<'de> for Spoofed {
    fn deserialize<D: plugins::serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Self, D::Error> {
        <bool as plugins::serde::Deserialize>::deserialize(deserializer).map(Self)
    }
}

impl Area for RoomAdditions {
    fn settings(&mut self) -> Vec<Named<'_>> {
        vec![("Show spoofed furni and MPUs", &mut self.spoofed)]
    }
}

fn additions(hotel: Option<HotelName>, room_id: i32) -> &'static [Addition] {
    match (hotel, room_id) {
        (Some(HotelName::Es), 106_298_941) => &HALL_ADDITIONS,
        (Some(HotelName::Es), 125_599_603) => &PIZZA_PLACE_ADDITIONS,
        _ => &[],
    }
}

fn spoofed_additions(enabled: bool, hotel: Option<HotelName>, room_id: i32) -> &'static [Addition] {
    if enabled {
        additions(hotel, room_id)
    } else {
        &[]
    }
}

fn align_to_surface(mut addition: Addition, surface_height: Option<f32>, keep_z: bool) -> Addition {
    if !keep_z && let Some(height) = surface_height {
        addition.z = f64::from(height);
    }
    addition
}

fn room_for_packet(
    current: Option<(HotelName, i32)>,
    info: Option<(HotelName, i32)>,
    last_room: Option<(HotelName, i32)>,
) -> Option<(HotelName, i32)> {
    match (current, info) {
        (Some(current), Some(info))
            if last_room == Some(current)
                && current != info
                && !additions(Some(info.0), info.1).is_empty() =>
        {
            Some(info)
        }
        (Some(current), _) => Some(current),
        (None, info) => info,
    }
}

fn teleport_destination(hotel: Option<HotelName>, room_id: i32, tile: Tile) -> Option<i32> {
    let destination = match (hotel, room_id) {
        (Some(HotelName::Es), 106_298_941) => 125_599_603,
        (Some(HotelName::Es), 125_599_603) => 106_298_941,
        _ => return None,
    };
    additions(hotel, room_id)
        .iter()
        .any(|addition| {
            addition.class == "room_wl15_teleblock" && addition.x == tile.x && addition.y == tile.y
        })
        .then_some(destination)
}

fn append(packet: &mut PacketIn, id: i32, addition: Addition) -> Option<()> {
    let at = crate::mpu::object_count_offset(&packet.body)?;
    let end = at.checked_add(4)?;
    let count = i32::from_be_bytes(packet.body.get(at..end)?.try_into().ok()?);
    let mut object = PacketIn::new(packet.name, Vec::new());
    let (x, y, direction, z) = (
        addition.x,
        addition.y,
        addition.direction / 45,
        format!("{:.1}", addition.z),
    );
    match addition.data {
        AdditionData::State => object.write((
            (id, -1, x, y, direction, z, "0.0".to_owned(), 0),
            4,
            (-1, 0, 0, addition.class.to_owned()),
        )),
        AdditionData::Background {
            offset_x,
            offset_y,
            offset_z,
            url,
        } => object.write((
            (id, -1, x, y, direction, z, "0.0".to_owned(), 0),
            (1, 5),
            (
                "state".to_owned(),
                "0".to_owned(),
                "imageUrl".to_owned(),
                url.to_owned(),
            ),
            (
                "offsetX".to_owned(),
                offset_x.to_owned(),
                "offsetY".to_owned(),
                offset_y.to_owned(),
            ),
            ("offsetZ".to_owned(), offset_z.to_owned()),
            (-1, 0, 0, addition.class.to_owned()),
        )),
    }
    packet.body[at..end].copy_from_slice(&(count + 1).to_be_bytes());
    packet.body.extend(object.body);
    Some(())
}

impl RoomAdditions {
    fn room_for_packet(&self) -> Option<(HotelName, i32)> {
        let info = Room
            .info()
            .and_then(|room| Hotel.name().map(|hotel| (hotel, room.id)));
        room_for_packet(self.current_room, info, self.last_room)
    }

    fn teleport(&mut self, tile: Tile) {
        if !self.spoofed.0 {
            return;
        }
        let current_room = Room
            .info()
            .and_then(|room| Hotel.name().map(|hotel| (hotel, room.id)))
            .or(self.current_room);
        let Some((hotel, room_id)) = current_room else {
            return;
        };
        if self.pending_destination.is_none()
            && let Some(destination) = teleport_destination(Some(hotel), room_id, tile)
        {
            self.pending_destination = Some(destination);
            Room.go(destination);
        }
    }

    fn additions_at(&self, hotel: HotelName, room_id: i32) -> Vec<Addition> {
        spoofed_additions(self.spoofed.0, Some(hotel), room_id)
            .iter()
            .copied()
            .map(|addition| {
                let fixed_pizza_mpu = hotel == HotelName::Es
                    && room_id == 125_599_603
                    && addition.class == "ads_background";
                align_to_surface(
                    addition,
                    Room.height((addition.x, addition.y)),
                    fixed_pizza_mpu,
                )
            })
            .collect()
    }

    fn apply_spoofed_setting(&mut self, reload_when_changed: bool) {
        let Some((hotel, room_id)) = Room
            .info()
            .and_then(|room| Hotel.name().map(|hotel| (hotel, room.id)))
        else {
            return;
        };
        let enabled = self.spoofed.0;
        if self.applied_spoofed == Some(enabled) {
            return;
        }
        self.applied_spoofed = Some(enabled);
        if reload_when_changed && !additions(Some(hotel), room_id).is_empty() {
            Room.reload();
        }
    }
}

#[events]
impl Events for RoomAdditions {
    fn settings_changed(&mut self) {
        self.apply_spoofed_setting(true);
    }

    // Keep Users subscribed: removing this route made the local avatar disappear in Spanish spoofed rooms.
    // The packet is unchanged; the client-side cause is unknown.
    #[packets(Incoming::Objects, Incoming::Users)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        if packet.name != Incoming::Objects {
            return;
        }
        let current_room = self.room_for_packet();
        let Some((hotel, room_id)) = current_room else {
            return;
        };
        let key = (hotel, room_id);
        if !self.spoofed.0 {
            return;
        }
        let additions = self.additions_at(hotel, room_id);
        if additions.is_empty() {
            return;
        }
        for (index, addition) in additions.iter().copied().enumerate() {
            let Some(id) = FAKE_ID.checked_add(index as i32) else {
                return;
            };
            if append(packet, id, addition).is_none() {
                return;
            }
        }
        self.last_room = Some(key);
    }

    fn arrived(&mut self, arrived: &Arrived) {
        self.teleport(arrived.tile);
    }

    fn moved(&mut self, moved: &Moved) {
        self.teleport(moved.to);
    }

    fn room_entered(&mut self, entered: &RoomEntered) {
        self.current_room = Hotel.name().map(|hotel| (hotel, entered.room.id));
        self.last_room = None;
        self.pending_destination = None;
        self.apply_spoofed_setting(entered.was_here);
    }

    fn room_left(&mut self) {
        self.current_room = None;
        self.last_room = None;
        self.pending_destination = None;
    }
}

impl RoomAdditions {
    pub fn draw_spoofed(&mut self, ui: &mut Ui) {
        ui.toggle("Show spoofed furni and MPUs", &mut self.spoofed.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_packets_pass_through_unchanged() {
        let mut additions = RoomAdditions::default();
        let body = vec![1, 2, 3];
        let mut packet = PacketIn::new(Incoming::Users, body.clone());

        additions.packet_in(&mut packet);

        assert_eq!(packet.body, body);
        assert!(!packet.is_cancelled());
    }

    #[test]
    fn only_the_two_spanish_rooms_get_additions() {
        assert_eq!(
            (
                additions(Some(HotelName::Es), 106_298_941).len(),
                additions(Some(HotelName::Es), 125_599_603).len(),
                additions(Some(HotelName::Com), 106_298_941).len(),
                additions(Some(HotelName::Es), 1).len()
            ),
            (3, 2, 0, 0)
        );
    }

    #[test]
    fn spoofed_objects_are_enabled_by_default() {
        assert!(RoomAdditions::default().spoofed.0);
        assert_eq!(
            spoofed_additions(
                RoomAdditions::default().spoofed.0,
                Some(HotelName::Es),
                106_298_941
            )
            .len(),
            HALL_ADDITIONS.len()
        );
    }

    #[test]
    fn spoofed_objects_and_teleports_can_be_disabled_without_affecting_the_definitions() {
        assert_eq!(
            spoofed_additions(false, Some(HotelName::Es), 106_298_941).len(),
            0
        );
        assert_eq!(
            spoofed_additions(true, Some(HotelName::Es), 106_298_941).len(),
            HALL_ADDITIONS.len()
        );
        assert_eq!(
            spoofed_additions(false, Some(HotelName::Es), 125_599_603).len(),
            0
        );
    }

    #[test]
    fn object_packets_use_the_new_room_info_if_the_cached_room_was_already_injected() {
        let old_room = (HotelName::Es, 106_298_941);
        let new_room = (HotelName::Es, 125_599_603);
        assert_eq!(
            room_for_packet(Some(old_room), Some(new_room), Some(old_room)),
            Some(new_room)
        );
        assert_eq!(
            room_for_packet(Some(new_room), Some(old_room), None),
            Some(new_room)
        );
    }

    #[test]
    fn injected_furni_uses_the_room_tile_surface_height_when_available() {
        let teleport = align_to_surface(PIZZA_PLACE_ADDITIONS[0], Some(2.0), false);
        assert_eq!(teleport.z, 2.0);
        let manually_positioned =
            align_to_surface(Addition { z: 4.0, ..teleport }, Some(9.0), true);
        assert_eq!(manually_positioned.z, 4.0);
    }

    #[test]
    fn pizza_place_injected_background_uses_the_confirmed_default_position() {
        let mpu = PIZZA_PLACE_ADDITIONS[1];
        assert_eq!((mpu.x, mpu.y, mpu.z), (15, 53, 4.0));
    }

    #[test]
    fn the_added_objects_keep_their_coordinates_and_background_data() {
        let hall = additions(Some(HotelName::Es), 106_298_941);
        assert_eq!(
            hall.iter()
                .map(|addition| (
                    addition.class,
                    addition.x,
                    addition.y,
                    addition.z,
                    addition.direction
                ))
                .collect::<Vec<_>>(),
            [
                ("room_wl15_teleblock", 9, 14, 0.0, 90),
                ("room_wl15_teleblock", 9, 15, 0.0, 90),
                ("ads_background", 9, 16, 0.0, 0),
            ]
        );
        assert_eq!(
            PIZZA_PLACE_ADDITIONS[0],
            Addition {
                class: "room_wl15_teleblock",
                x: 8,
                y: 41,
                z: 2.0,
                direction: 0,
                data: AdditionData::State,
            }
        );
        assert_eq!(
            PIZZA_PLACE_ADDITIONS[1].data,
            AdditionData::Background {
                offset_x: "13",
                offset_y: "3",
                offset_z: "9892",
                url: "https://github.com/LilithRainbows/HabboExperiments/releases/download/latest/PizzaPlaceMpu.png",
            }
        );
    }

    #[test]
    fn it_appends_objects_after_the_existing_owner_list_and_count() {
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((1, 5, "Pip".to_owned(), 0));
        assert!(append(&mut packet, FAKE_ID, HALL_ADDITIONS[0]).is_some());

        let mut fields = packet.fields();
        assert_eq!(fields.take::<i32>(), Some(1));
        assert_eq!(fields.take::<(i32, String)>(), Some((5, "Pip".to_owned())));
        assert_eq!(fields.take::<i32>(), Some(1));
        assert_eq!(
            fields.take::<(i32, i32, i32, i32, i32, String, String, i32)>(),
            Some((FAKE_ID, -1, 9, 14, 2, "0.0".to_owned(), "0.0".to_owned(), 0))
        );
        assert_eq!(fields.take::<i32>(), Some(4));
        assert_eq!(
            fields.take::<(i32, i32, i32, String)>(),
            Some((-1, 0, 0, "room_wl15_teleblock".to_owned()))
        );
    }

    #[test]
    fn it_can_append_the_same_fake_ids_to_later_object_packets() {
        for _ in 0..2 {
            let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
            packet.write((0, 0));
            for (index, addition) in PIZZA_PLACE_ADDITIONS.iter().copied().enumerate() {
                assert!(append(&mut packet, FAKE_ID + index as i32, addition).is_some());
            }
            assert_eq!(packet.read::<(i32, i32)>(), Some((0, 2)));
        }
    }

    #[test]
    fn injected_background_keeps_its_map_and_position() {
        let addition = PIZZA_PLACE_ADDITIONS[1];
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((0, 0));
        assert!(append(&mut packet, FAKE_ID, addition).is_some());

        let mut fields = packet.fields();
        assert_eq!(fields.take::<i32>(), Some(0));
        assert_eq!(fields.take::<i32>(), Some(1));
        assert_eq!(
            fields.take::<(i32, i32, i32, i32, i32, String, String, i32)>(),
            Some((
                FAKE_ID,
                -1,
                15,
                53,
                0,
                "4.0".to_owned(),
                "0.0".to_owned(),
                0
            ))
        );
        assert_eq!(fields.take::<i32>(), Some(1));
        assert_eq!(fields.take::<i32>(), Some(5));
        assert_eq!(
            fields.take::<(String, String, String, String)>(),
            Some((
                "state".to_owned(),
                "0".to_owned(),
                "imageUrl".to_owned(),
                "https://github.com/LilithRainbows/HabboExperiments/releases/download/latest/PizzaPlaceMpu.png".to_owned()
            ))
        );
        assert_eq!(
            fields.take::<(String, String, String, String)>(),
            Some((
                "offsetX".to_owned(),
                "13".to_owned(),
                "offsetY".to_owned(),
                "3".to_owned()
            ))
        );
        assert_eq!(
            fields.take::<(String, String)>(),
            Some(("offsetZ".to_owned(), "9892".to_owned()))
        );
        assert_eq!(
            fields.take::<(i32, i32, i32, String)>(),
            Some((-1, 0, 0, "ads_background".to_owned()))
        );
    }

    #[test]
    fn injected_teleports_have_the_expected_wire_rotation_and_floor_height() {
        for (index, addition) in HALL_ADDITIONS.iter().take(2).enumerate() {
            let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
            packet.write((0, 0));
            assert!(append(&mut packet, FAKE_ID + index as i32, *addition).is_some());

            let mut fields = packet.fields();
            assert_eq!(fields.take::<i32>(), Some(0));
            assert_eq!(fields.take::<i32>(), Some(1));
            assert_eq!(
                fields.take::<(i32, i32, i32, i32, i32, String, String, i32)>(),
                Some((
                    FAKE_ID + index as i32,
                    -1,
                    addition.x,
                    addition.y,
                    2,
                    "0.0".to_owned(),
                    "0.0".to_owned(),
                    0
                ))
            );
        }

        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((0, 0));
        assert!(append(&mut packet, FAKE_ID, PIZZA_PLACE_ADDITIONS[0]).is_some());
        let mut fields = packet.fields();
        assert_eq!(fields.take::<i32>(), Some(0));
        assert_eq!(fields.take::<i32>(), Some(1));
        assert_eq!(
            fields.take::<(i32, i32, i32, i32, i32, String, String, i32)>(),
            Some((
                FAKE_ID,
                -1,
                8,
                41,
                0,
                format!("{:.1}", PIZZA_PLACE_ADDITIONS[0].z),
                "0.0".to_owned(),
                0
            ))
        );
    }

    #[test]
    fn fake_teleports_go_between_the_two_spanish_rooms() {
        assert_eq!(
            teleport_destination(Some(HotelName::Es), 106_298_941, (9, 14).into()),
            Some(125_599_603)
        );
        assert_eq!(
            teleport_destination(Some(HotelName::Es), 106_298_941, (9, 15).into()),
            Some(125_599_603)
        );
        assert_eq!(
            teleport_destination(Some(HotelName::Es), 125_599_603, (8, 41).into()),
            Some(106_298_941)
        );
        assert_eq!(
            teleport_destination(Some(HotelName::Com), 106_298_941, (9, 14).into()),
            None
        );
        assert_eq!(
            teleport_destination(Some(HotelName::Es), 106_298_941, (1, 1).into()),
            None
        );
    }
}
