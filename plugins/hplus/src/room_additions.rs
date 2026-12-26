use plugins::prelude::*;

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
    #[skip]
    last_room: Option<(HotelName, i32)>,
    #[skip]
    current_room: Option<(HotelName, i32)>,
    #[skip]
    pending_destination: Option<i32>,
    #[skip]
    position_override: Option<(HotelName, i32, i32, i32, i32)>,
    #[skip]
    objects_packets: u32,
    #[skip]
    last_packet: String,
}

fn additions(hotel: Option<HotelName>, room_id: i32) -> &'static [Addition] {
    match (hotel, room_id) {
        (Some(HotelName::Es), 106_298_941) => &HALL_ADDITIONS,
        (Some(HotelName::Es), 125_599_603) => &PIZZA_PLACE_ADDITIONS,
        _ => &[],
    }
}

fn with_position(
    mut addition: Addition,
    room: (HotelName, i32),
    position_override: Option<(HotelName, i32, i32, i32, i32)>,
) -> Addition {
    if addition.class == "ads_background"
        && let Some((hotel, room_id, x, y, z)) = position_override
        && room == (hotel, room_id)
    {
        (addition.x, addition.y, addition.z) = (x, y, f64::from(z));
    }
    addition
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

fn count_at(packet: &PacketIn) -> Option<usize> {
    let mut fields = packet.fields();
    for _ in 0..fields.take::<i32>()? {
        fields.take::<(i32, String)>()?;
    }
    Some(packet.body.len() - fields.rest().len())
}

fn append(packet: &mut PacketIn, id: i32, addition: Addition) -> Option<()> {
    let at = count_at(packet)?;
    let count = i32::from_be_bytes(packet.body.get(at..at + 4)?.try_into().ok()?);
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
    packet.body[at..at + 4].copy_from_slice(&(count + 1).to_be_bytes());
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
        additions(Some(hotel), room_id)
            .iter()
            .copied()
            .map(|addition| {
                let addition = with_position(addition, (hotel, room_id), self.position_override);
                let custom_position = addition.class == "ads_background"
                    && self.position_override.is_some_and(
                        |(override_hotel, override_room, _, _, _)| {
                            (hotel, room_id) == (override_hotel, override_room)
                        },
                    );
                let fixed_pizza_mpu = hotel == HotelName::Es
                    && room_id == 125_599_603
                    && addition.class == "ads_background";
                align_to_surface(
                    addition,
                    Room.height((addition.x, addition.y)),
                    custom_position || fixed_pizza_mpu,
                )
            })
            .collect()
    }

    fn diagnostics(&self) -> String {
        let current = self.current_room;
        let info = Room.info();
        let info_room = info
            .as_ref()
            .and_then(|room| Hotel.name().map(|hotel| (hotel, room.id)));
        let room = info_room.or(current);
        let mut report = format!(
            "room={room:?}; cached={current:?}; info={}",
            info.as_ref().map_or_else(
                || "none".to_owned(),
                |room| format!("{}x{}", room.width, room.length)
            )
        );
        if let Some((hotel, room_id)) = room {
            let tiles = Room.tiles();
            let has_tile = |x, y| tiles.iter().any(|tile| tile.x == x && tile.y == y);
            let (teleport_tile, mpu_tile, configured_mpu) = match (hotel, room_id) {
                (HotelName::Es, 106_298_941) => ((9, 14), (9, 16), (9, 16, 0)),
                (HotelName::Es, 125_599_603) => {
                    let position = self
                        .position_override
                        .filter(|(override_hotel, override_room, _, _, _)| {
                            (*override_hotel, *override_room) == (hotel, room_id)
                        })
                        .map(|(_, _, x, y, z)| (x, y, z))
                        .unwrap_or((15, 53, 4));
                    ((8, 41), (position.0, position.1), position)
                }
                _ => ((-1, -1), (-1, -1), (-1, -1, -1)),
            };
            report.push_str(&format!(
                "; floor_tiles={}; teleport_tile={:?}; teleport_floor={}; teleport_surface={:?}; mpu_position={:?}; mpu_floor={}; mpu_surface={:?}",
                tiles.len(),
                teleport_tile,
                has_tile(teleport_tile.0, teleport_tile.1),
                Room.height(Tile::from(teleport_tile)),
                configured_mpu,
                has_tile(mpu_tile.0, mpu_tile.1),
                Room.height(Tile::from(mpu_tile))
            ));
        }
        let fake_teleport = Furniture.with_id(FAKE_ID.into());
        report.push_str(&format!(
            "; fake_teleport={:?}",
            fake_teleport.map(|furni| (furni.tile, furni.height, furni.direction, furni.state))
        ));
        report.push_str(&format!(
            "; Objects_seen={}; last_packet={}",
            self.objects_packets,
            if self.last_packet.is_empty() {
                "none"
            } else {
                &self.last_packet
            }
        ));
        report
    }
}

#[events]
impl Events for RoomAdditions {
    #[packets(Incoming::Objects)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        self.objects_packets = self.objects_packets.saturating_add(1);
        let current_room = self.room_for_packet();
        let Some((hotel, room_id)) = current_room else {
            self.last_packet = "no_room".to_owned();
            return;
        };
        let key = (hotel, room_id);
        let additions = self.additions_at(hotel, room_id);
        if additions.is_empty() {
            self.last_packet = format!("{hotel:?}:{room_id},not_target");
            return;
        }
        let original_count = count_at(packet)
            .and_then(|at| packet.body.get(at..at + 4))
            .and_then(|bytes| bytes.try_into().ok())
            .map(i32::from_be_bytes);
        for (index, addition) in additions.iter().copied().enumerate() {
            let Some(id) = FAKE_ID.checked_add(index as i32) else {
                self.last_packet = "fake_id_overflow".to_owned();
                return;
            };
            if append(packet, id, addition).is_none() {
                self.last_packet = format!("{hotel:?}:{room_id},malformed_packet");
                return;
            }
        }
        self.last_room = Some(key);
        self.last_packet = format!(
            "{hotel:?}:{room_id},injected={},before={original_count:?},after={}",
            additions.len(),
            original_count
                .map(|count| count + additions.len() as i32)
                .unwrap_or_default()
        );
    }

    fn moved(&mut self, moved: &Moved) {
        self.teleport(moved.to);
    }

    fn arrived(&mut self, arrived: &Arrived) {
        self.teleport(arrived.tile);
    }

    fn room_entered(&mut self, entered: &RoomEntered) {
        self.current_room = Hotel.name().map(|hotel| (hotel, entered.room.id));
        self.last_room = None;
        self.pending_destination = None;
    }

    fn room_left(&mut self) {
        self.current_room = None;
        self.last_room = None;
        self.pending_destination = None;
    }
}

#[actions]
impl RoomAdditions {
    /// Repositions this room's injected background and reloads the room.
    #[command("mpupos")]
    fn move_injected_background(&mut self, x: i32, y: i32, z: i32) {
        let Some((hotel, room_id)) = Room
            .info()
            .and_then(|room| Hotel.name().map(|hotel| (hotel, room.id)))
            .or(self.current_room)
        else {
            Chat.notice("You are not in a room");
            return;
        };
        if !additions(Some(hotel), room_id)
            .iter()
            .any(|addition| addition.class == "ads_background")
        {
            Chat.notice("There is no injected background in this room");
            return;
        }
        self.position_override = Some((hotel, room_id, x, y, z));
        self.last_room = None;
        self.last_packet.clear();
        Chat.notice("Reloading room to move injected background");
        Room.reload();
    }

    /// Copies diagnostics about the room and injected objects.
    #[command("mpudebug")]
    fn debug_injected_objects(&mut self) {
        Clipboard.write(self.diagnostics());
        Chat.notice("Room injection diagnostics copied");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn injected_background_position_override_only_applies_in_its_room() {
        let background = PIZZA_PLACE_ADDITIONS[1];
        let override_position = Some((HotelName::Es, 125_599_603, 2, 3, 4));
        let moved = with_position(background, (HotelName::Es, 125_599_603), override_position);
        assert_eq!((moved.x, moved.y, moved.z), (2, 3, 4.0));

        let other_room = with_position(background, (HotelName::Es, 106_298_941), override_position);
        assert_eq!(
            (other_room.x, other_room.y, other_room.z),
            (background.x, background.y, background.z)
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
