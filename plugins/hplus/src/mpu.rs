use plugins::prelude::*;

const FAKE_ID: i32 = 2_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RoomKey {
    hotel: Option<HotelName>,
    id: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ManualMpu {
    room: RoomKey,
    url: String,
    x: i32,
    y: i32,
    z: i32,
    offset_x: i32,
    offset_y: i32,
    offset_z: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Background {
    url: String,
    offset_x: String,
    offset_y: String,
    offset_z: String,
    x: i32,
    y: i32,
    z: String,
}

#[part]
pub struct Mpu {
    #[skip]
    manual: Vec<ManualMpu>,
    #[skip]
    detected: Vec<Background>,
    #[skip]
    detected_room: Option<RoomKey>,
}

fn room_key() -> Option<RoomKey> {
    Room.info().map(|room| RoomKey {
        hotel: Hotel.name(),
        id: room.id,
    })
}

struct ObjectFields<'a> {
    body: &'a [u8],
    at: usize,
}

impl<'a> ObjectFields<'a> {
    fn new(body: &'a [u8]) -> Self {
        Self { body, at: 0 }
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(length)?;
        let bytes = self.body.get(self.at..end)?;
        self.at = end;
        Some(bytes)
    }

    fn int(&mut self) -> Option<i32> {
        self.take(4)?.try_into().ok().map(i32::from_be_bytes)
    }

    fn text(&mut self) -> Option<&'a [u8]> {
        let length = u16::from_be_bytes(self.take(2)?.try_into().ok()?) as usize;
        self.take(length)
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.int()?)
            .ok()
            .filter(|count| *count <= self.body.len())
    }

    fn data_map(&mut self) -> Option<DataMap<'a>> {
        let kind = self.int()?;
        let mut data = DataMap::default();
        match kind & 0xFF {
            0 => {
                self.text()?;
            }
            1 => {
                for _ in 0..self.count()? {
                    data.remember(self.text()?, self.text()?);
                }
            }
            2 => {
                for _ in 0..self.count()? {
                    self.text()?;
                }
            }
            3 => {
                self.text()?;
                self.int()?;
            }
            5 => {
                for _ in 0..self.count()? {
                    self.int()?;
                }
            }
            6 => {
                self.text()?;
                self.int()?;
                self.int()?;
                for _ in 0..self.count()? {
                    self.int()?;
                    for _ in 0..self.count()? {
                        self.text()?;
                    }
                }
            }
            7 => {
                self.text()?;
                self.int()?;
                self.int()?;
            }
            _ => {}
        }
        if kind & 256 != 0 {
            self.int()?;
            self.int()?;
        }
        Some(data)
    }
}

#[derive(Default)]
struct DataMap<'a> {
    image_url: Option<&'a [u8]>,
    offset_x: Option<&'a [u8]>,
    offset_y: Option<&'a [u8]>,
    offset_z: Option<&'a [u8]>,
}

impl<'a> DataMap<'a> {
    fn remember(&mut self, key: &'a [u8], value: &'a [u8]) {
        let slot = match key {
            b"imageUrl" => &mut self.image_url,
            b"offsetX" => &mut self.offset_x,
            b"offsetY" => &mut self.offset_y,
            b"offsetZ" => &mut self.offset_z,
            _ => return,
        };
        if slot.is_none() {
            *slot = Some(value);
        }
    }
}

pub(crate) fn object_count_offset(body: &[u8]) -> Option<usize> {
    let mut fields = ObjectFields::new(body);
    for _ in 0..fields.count()? {
        fields.int()?;
        fields.text()?;
    }
    Some(fields.at)
}

fn add_background(packet: &mut PacketIn, id: i32, mpu: &ManualMpu) -> Option<()> {
    let at = object_count_offset(&packet.body)?;
    let end = at.checked_add(4)?;
    let count = i32::from_be_bytes(packet.body.get(at..end)?.try_into().ok()?);
    let mut object = PacketIn::new(packet.name, Vec::new());
    object.write((
        (
            id,
            -1,
            mpu.x,
            mpu.y,
            2,
            format!("{:.1}", mpu.z),
            "0.0".to_owned(),
            0,
        ),
        (1, 5),
        (
            "state".to_owned(),
            "0".to_owned(),
            "imageUrl".to_owned(),
            mpu.url.clone(),
        ),
        (
            "offsetX".to_owned(),
            mpu.offset_x.to_string(),
            "offsetY".to_owned(),
            mpu.offset_y.to_string(),
        ),
        ("offsetZ".to_owned(), mpu.offset_z.to_string()),
        (-1, 0, 0, "ads_background".to_owned()),
    ));
    packet.body[at..end].copy_from_slice(&(count + 1).to_be_bytes());
    packet.body.extend(object.body);
    Some(())
}

fn read_backgrounds(packet: &PacketIn) -> Option<Vec<Background>> {
    if packet.name != Incoming::Objects {
        return None;
    }
    let mut fields = ObjectFields::new(&packet.body);
    for _ in 0..fields.count()? {
        fields.int()?;
        fields.text()?;
    }
    let count = fields.count()?;
    let mut backgrounds = Vec::new();
    for _ in 0..count {
        fields.int()?;
        let kind = fields.int()?;
        let x = fields.int()?;
        let y = fields.int()?;
        fields.int()?;
        let z = fields.text()?;
        fields.text()?;
        fields.int()?;
        let data = fields.data_map()?;
        fields.int()?;
        fields.int()?;
        fields.int()?;
        if kind < 0 {
            fields.text()?;
        }
        if let Some(url) = data.image_url {
            backgrounds.push(Background {
                url: String::from_utf8_lossy(url).into_owned(),
                offset_x: data.offset_x.map_or_else(
                    || "?".to_owned(),
                    |value| String::from_utf8_lossy(value).into_owned(),
                ),
                offset_y: data.offset_y.map_or_else(
                    || "?".to_owned(),
                    |value| String::from_utf8_lossy(value).into_owned(),
                ),
                offset_z: data.offset_z.map_or_else(
                    || "?".to_owned(),
                    |value| String::from_utf8_lossy(value).into_owned(),
                ),
                x,
                y,
                z: String::from_utf8_lossy(z).into_owned(),
            })
        }
    }
    Some(backgrounds)
}

fn display_number(value: &str) -> String {
    let Ok(number) = value.parse::<f64>() else {
        return value.to_owned();
    };
    let rounded = format!("{number:.2}");
    rounded
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn debug_line(background: &Background) -> String {
    format!(
        "ImageUrl: {} - Offset (X, Y, Z): {}, {}, {} - Position (X, Y, Z): {}, {}, {}",
        background.url,
        background.offset_x,
        background.offset_y,
        background.offset_z,
        background.x,
        background.y,
        display_number(&background.z)
    )
}

fn debug_text(backgrounds: &[Background]) -> String {
    backgrounds
        .iter()
        .map(debug_line)
        .collect::<Vec<_>>()
        .join("\n")
}

impl Mpu {
    fn add_to_room(&mut self, room: RoomKey, mpu: ManualMpu) {
        self.manual.push(ManualMpu { room, ..mpu });
    }

    fn latest_in_room(&mut self, room: RoomKey) -> Option<&mut ManualMpu> {
        self.manual.iter_mut().rev().find(|mpu| mpu.room == room)
    }

    fn clear_room(&mut self, room: RoomKey) -> bool {
        let before = self.manual.len();
        self.manual.retain(|mpu| mpu.room != room);
        self.manual.len() != before
    }

    fn remember_detected(&mut self, room: RoomKey, backgrounds: Vec<Background>) {
        if self.detected_room != Some(room) {
            self.detected.clear();
            self.detected_room = Some(room);
        }
        for background in backgrounds {
            if !self.detected.contains(&background) {
                self.detected.push(background);
            }
        }
    }

    fn append_for_room(&self, packet: &mut PacketIn, room: RoomKey) {
        let mut index = 0i32;
        for mpu in self.manual.iter().filter(|mpu| mpu.room == room) {
            if let Some(id) = FAKE_ID.checked_add(index) {
                let _ = add_background(packet, id, mpu);
            }
            index = index.saturating_add(1);
        }
    }

    fn report_detected(&self) {
        if self.detected_room != room_key() || self.detected.is_empty() {
            Chat.notice("No ads_background MPUs were found in this room");
            return;
        }
        Clipboard.write(debug_text(&self.detected));
        Chat.notice("MPU debug copied to clipboard");
    }
}

#[events]
impl Events for Mpu {
    #[packets(Incoming::Objects)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        let room = room_key();
        if let Some(room) = room {
            self.append_for_room(packet, room);
        }
        if let (Some(room), Some(backgrounds)) = (room, read_backgrounds(packet)) {
            self.remember_detected(room, backgrounds);
        }
    }
}

#[actions]
impl Mpu {
    /// Adds a custom background in this room and reloads it to apply the change.
    #[command("mpu")]
    fn place(&mut self, url: String) {
        let (Some(room), Some(tile)) = (room_key(), Me.tile()) else {
            Chat.notice("You are not in a room");
            return;
        };
        self.add_to_room(
            room,
            ManualMpu {
                room,
                url: url.trim().to_owned(),
                x: tile.x,
                y: tile.y,
                z: 0,
                offset_x: 0,
                offset_y: 0,
                offset_z: 0,
            },
        );
        Chat.notice("Reloading room to apply background");
        Room.reload();
    }

    /// Changes the picture offset of the latest background added in this room.
    #[command("mpuoffset")]
    fn shift(&mut self, x: i32, y: i32, z: i32) {
        let Some(room) = room_key() else {
            Chat.notice("You are not in a room");
            return;
        };
        let Some(mpu) = self.latest_in_room(room) else {
            Chat.notice("Add an MPU in this room first");
            return;
        };
        (mpu.offset_x, mpu.offset_y, mpu.offset_z) = (x, y, z);
        Chat.notice("Reloading room to apply background offsets");
        Room.reload();
    }

    /// Removes every background added manually in this room.
    #[command("nompu")]
    fn remove(&mut self) {
        let Some(room) = room_key() else {
            Chat.notice("You are not in a room");
            return;
        };
        if !self.clear_room(room) {
            Chat.notice("There are no manually added MPUs in this room");
            return;
        }
        Chat.notice("Reloading room to remove backgrounds");
        Room.reload();
    }

    /// Repositions the latest background added in this room.
    #[command("mpupos")]
    fn move_background(&mut self, x: i32, y: i32, z: i32) {
        let Some(room) = room_key() else {
            Chat.notice("You are not in a room");
            return;
        };
        let Some(mpu) = self.latest_in_room(room) else {
            Chat.notice("Add an MPU in this room first");
            return;
        };
        (mpu.x, mpu.y, mpu.z) = (x, y, z);
        Chat.notice("Reloading room to move background");
        Room.reload();
    }

    /// Shows each detected ads_background URL, its offsets and position in the room.
    #[command("mpudebug")]
    fn debug(&mut self) {
        self.report_detected();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_room(id: i32) -> RoomKey {
        RoomKey {
            hotel: Some(HotelName::Es),
            id,
        }
    }

    fn packet() -> PacketIn {
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((0, 0));
        packet
    }

    #[test]
    fn manually_added_backgrounds_keep_room_scoped_offsets_and_positions() {
        let first = test_room(1);
        let second = test_room(2);
        let mut mpu = Mpu::default();
        mpu.add_to_room(
            first,
            ManualMpu {
                room: first,
                url: "https://example.test/first.png".to_owned(),
                x: 1,
                y: 2,
                z: 0,
                offset_x: 0,
                offset_y: 0,
                offset_z: 0,
            },
        );
        mpu.add_to_room(
            second,
            ManualMpu {
                room: second,
                url: "https://example.test/second.png".to_owned(),
                x: 3,
                y: 4,
                z: 0,
                offset_x: 0,
                offset_y: 0,
                offset_z: 0,
            },
        );
        let latest = mpu.latest_in_room(first).expect("first room has an MPU");
        (
            latest.offset_x,
            latest.offset_y,
            latest.offset_z,
            latest.x,
            latest.y,
            latest.z,
        ) = (13, 3, 9892, 15, 53, 4);

        assert_eq!(
            (mpu.manual[0].offset_x, mpu.manual[0].x, mpu.manual[0].z),
            (13, 15, 4)
        );
        assert_eq!(
            (mpu.manual[1].offset_x, mpu.manual[1].x, mpu.manual[1].z),
            (0, 3, 0)
        );
    }

    #[test]
    fn removing_mp_us_only_clears_the_current_room() {
        let first = test_room(1);
        let second = test_room(2);
        let mut mpu = Mpu::default();
        for room in [first, second] {
            mpu.add_to_room(
                room,
                ManualMpu {
                    room,
                    url: "https://example.test/background.png".to_owned(),
                    x: 1,
                    y: 2,
                    z: 0,
                    offset_x: 0,
                    offset_y: 0,
                    offset_z: 0,
                },
            );
        }

        assert!(mpu.clear_room(first));
        assert_eq!(mpu.manual.len(), 1);
        assert_eq!(mpu.manual[0].room, second);
    }

    #[test]
    fn object_packets_report_each_ads_background_with_its_file_offsets_and_position() {
        let mut packet = packet();
        packet.write((
            0,
            1,
            (42, 13, 15, 53, 0, "4.25", "0.0", 0),
            (
                1,
                5,
                (
                    "state",
                    "0",
                    "imageUrl",
                    "https://example.test/PizzaPlaceMpu.png?version=1",
                ),
                ("offsetX", "13", "offsetY", "3"),
                ("offsetZ", "9892"),
            ),
            (-1, 0, 7),
        ));
        let room = test_room(1);
        add_background(
            &mut packet,
            FAKE_ID,
            &ManualMpu {
                room,
                url: "https://example.test/manual.png".to_owned(),
                x: 3,
                y: 4,
                z: 2,
                offset_x: -1,
                offset_y: 5,
                offset_z: 9,
            },
        )
        .expect("append manually added background");
        let backgrounds = read_backgrounds(&packet).expect("parse objects");

        assert_eq!(backgrounds.len(), 2);
        assert_eq!(
            debug_line(&backgrounds[0]),
            "ImageUrl: https://example.test/PizzaPlaceMpu.png?version=1 - Offset (X, Y, Z): 13, 3, 9892 - Position (X, Y, Z): 15, 53, 4.25"
        );
        assert_eq!(
            debug_line(&backgrounds[1]),
            "ImageUrl: https://example.test/manual.png - Offset (X, Y, Z): -1, 5, 9 - Position (X, Y, Z): 3, 4, 2"
        );
    }

    #[test]
    fn malformed_or_unrelated_packets_are_not_reported_as_backgrounds() {
        let mut packet = PacketIn::new(Incoming::Users, Vec::new());
        packet.write((0, 0));
        assert_eq!(read_backgrounds(&packet), None);

        let mut malformed = PacketIn::new(Incoming::Objects, Vec::new());
        malformed.write((0, 1, FAKE_ID, -1));
        assert_eq!(read_backgrounds(&malformed), None);
    }

    #[test]
    fn large_object_packets_without_backgrounds_are_parsed() {
        let mut packet = packet();
        packet.write((0, 2_000));
        for id in 0..2_000 {
            let mut object = PacketIn::new(Incoming::Objects, Vec::new());
            object.write(((id, 13, 1, 2, 0, "0.0", "0.0", 0), (0, "1"), (-1, 0, 7)));
            packet.body.extend(object.body);
        }

        assert_eq!(read_backgrounds(&packet), Some(Vec::new()));
    }

    #[test]
    fn object_without_background_properties_is_not_reported() {
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((
            0,
            1,
            (42, 13, 15, 53, 0, "4.0", "0.0", 0),
            (0, "1"),
            (-1, 0, 7, "chair".to_owned()),
        ));
        assert_eq!(read_backgrounds(&packet), Some(Vec::new()));
    }

    #[test]
    fn unknown_stuff_data_types_do_not_hide_backgrounds_later_in_the_packet() {
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((
            0,
            2,
            (1, 12, 1, 2, 0, "0.0", "0.0", 0),
            4,
            (0, 0, 0),
            (42, 13, 15, 53, 0, "4.25", "0.0", 0),
            (
                1,
                5,
                (
                    "state",
                    "0",
                    "imageUrl",
                    "https://example.test/PizzaPlaceMpu.png",
                ),
                ("offsetX", "13", "offsetY", "3"),
                ("offsetZ", "9892"),
            ),
            (-1, 0, 7),
        ));

        let backgrounds = read_backgrounds(&packet).expect("parse objects");
        assert_eq!(backgrounds.len(), 1);
        assert_eq!(
            debug_line(&backgrounds[0]),
            "ImageUrl: https://example.test/PizzaPlaceMpu.png - Offset (X, Y, Z): 13, 3, 9892 - Position (X, Y, Z): 15, 53, 4.25"
        );
    }

    #[test]
    fn backgrounds_with_only_an_image_url_are_still_reported() {
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((
            0,
            1,
            (42, 13, 15, 53, 0, "4.25", "0.0", 0),
            (1, 1, ("imageUrl", "https://example.test/background.png")),
            (-1, 0, 7),
        ));

        let backgrounds = read_backgrounds(&packet).expect("parse objects");
        assert_eq!(backgrounds.len(), 1);
        assert_eq!(
            debug_line(&backgrounds[0]),
            "ImageUrl: https://example.test/background.png - Offset (X, Y, Z): ?, ?, ? - Position (X, Y, Z): 15, 53, 4.25"
        );
    }

    #[test]
    fn debug_output_copies_every_url_on_a_separate_line() {
        let backgrounds: Vec<_> = (0..8)
            .map(|index| Background {
                url: format!(
                    "https://example.test/releases/{index}/{}",
                    "image".repeat(20)
                ),
                offset_x: "13".to_owned(),
                offset_y: "3".to_owned(),
                offset_z: "9892".to_owned(),
                x: index,
                y: index + 1,
                z: "4.0".to_owned(),
            })
            .collect();

        let text = debug_text(&backgrounds);
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), backgrounds.len());
        for (line, background) in lines.iter().zip(&backgrounds) {
            assert!(line.contains(&background.url));
        }
    }

    #[test]
    fn detected_backgrounds_accumulate_per_room_and_do_not_cross_room_boundaries() {
        let first_room = test_room(1);
        let second_room = test_room(2);
        let background = |file: &str| Background {
            url: format!("https://example.test/{file}"),
            offset_x: "1".to_owned(),
            offset_y: "2".to_owned(),
            offset_z: "3".to_owned(),
            x: 4,
            y: 5,
            z: "6.0".to_owned(),
        };
        let first = background("first.png");
        let second = background("second.png");
        let mut mpu = Mpu::default();

        mpu.remember_detected(first_room, vec![first.clone()]);
        mpu.remember_detected(first_room, vec![first.clone(), second.clone()]);
        assert_eq!(mpu.detected, [first, second]);

        mpu.remember_detected(second_room, vec![background("other-room.png")]);
        assert_eq!(mpu.detected.len(), 1);
        assert_eq!(mpu.detected_room, Some(second_room));
    }
}
