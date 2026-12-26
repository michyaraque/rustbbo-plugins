use plugins::prelude::*;

/// A number no real furni uses.
const FAKE_ID: i32 = 2_000_000_000;

/// A room background of your own, added to the list of furni that arrives when you enter a room.
#[part]
pub struct Mpu {
    url: String,
    x: i32,
    y: i32,
    offset_x: i32,
    offset_y: i32,
    offset_z: i32,
}

/// Where the number of furni is: after the list of owners.
fn count_at(packet: &PacketIn) -> Option<usize> {
    let mut fields = packet.fields();
    for _ in 0..fields.take::<i32>()? {
        fields.take::<(i32, String)>()?;
    }
    Some(packet.body.len() - fields.rest().len())
}

fn add_background(
    packet: &mut PacketIn,
    url: &str,
    (x, y): (i32, i32),
    offsets: [i32; 3],
) -> Option<()> {
    let [offset_x, offset_y, offset_z] = offsets.map(|offset| offset.to_string());
    let at = count_at(packet)?;
    let count = i32::from_be_bytes(packet.body.get(at..at + 4)?.try_into().ok()?);
    let mut object = PacketIn::new(packet.name, Vec::new());
    object.write((
        // Id, kind (negative: the class goes at the end), x, y, direction (0-7), height, size, extra.
        (FAKE_ID, -1, x, y, 2, "0.0".to_owned(), "0.0".to_owned(), 0),
        // Data as a map of 5 pairs.
        (1, 5),
        (
            "state".to_owned(),
            "0".to_owned(),
            "imageUrl".to_owned(),
            url.to_owned(),
        ),
        (
            "offsetX".to_owned(),
            offset_x,
            "offsetY".to_owned(),
            offset_y,
        ),
        ("offsetZ".to_owned(), offset_z),
        // Expiry, usage, owner, class.
        (-1, 0, 0, "ads_background".to_owned()),
    ));
    packet.body[at..at + 4].copy_from_slice(&(count + 1).to_be_bytes());
    packet.body.extend(object.body);
    Some(())
}

#[events]
impl Events for Mpu {
    #[packets(Incoming::Objects)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        // Every part hears the packets that any of them asked for, so the name has to be checked.
        if packet.name == Incoming::Objects && !self.url.is_empty() {
            let offsets = [self.offset_x, self.offset_y, self.offset_z];
            add_background(packet, &self.url, (self.x, self.y), offsets);
        }
    }
}

#[actions]
impl Mpu {
    /// Puts your background at your tile and reloads the room.
    #[command("mpu")]
    fn place(&mut self, url: String) {
        let Some(tile) = Me.tile() else { return };
        (self.url, self.x, self.y) = (url.trim().to_owned(), tile.x, tile.y);
        Chat.notice("Reloading room to apply background");
        Room.reload();
    }

    /// Changes the picture offset of your background and reloads the room.
    #[command("mpuoffset")]
    fn shift(&mut self, x: i32, y: i32, z: i32) {
        (self.offset_x, self.offset_y, self.offset_z) = (x, y, z);
        Chat.notice("Reloading room to apply background offsets");
        Room.reload();
    }

    /// Removes your background. Enter the room again.
    #[command("nompu")]
    fn remove(&mut self) {
        self.url.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_adds_one_to_the_count_after_the_owners() {
        let mut packet = PacketIn::new(Incoming::Objects, Vec::new());
        packet.write((1, 5, "Pip".to_owned(), 0));
        assert!(add_background(&mut packet, "https://a/b.png", (1, 2), [0; 3]).is_some());
        assert_eq!(
            packet.read::<(i32, i32, String, i32, i32, i32)>(),
            Some((1, 5, "Pip".to_owned(), 1, FAKE_ID, -1))
        );
    }
}

#[cfg(test)]
mod tests_of_names {
    use super::*;

    #[test]
    fn other_packets_are_left_as_they_were() {
        let mut mpu = Mpu {
            url: "https://a/b.png".into(),
            ..Mpu::default()
        };
        let mut users = PacketIn::new(Incoming::Users, Vec::new());
        users.write((1, 5, "Pip".to_owned(), 0));
        let before = users.clone();
        mpu.packet_in(&mut users);
        assert_eq!(users, before);
    }
}
