use plugins::prelude::*;

const MONSTERPLANT: &str = "16";

/// Treats, one by one, the monster plants of the room that are alive and need it.
#[part]
pub struct Plants {
    /// The monster plants seen coming into a room: their number, and whether they are dead.
    #[skip]
    seen: Vec<(i32, bool)>,
    /// Plants that are still to be asked about.
    #[skip]
    queue: Vec<i32>,
    #[skip]
    running: bool,
    #[skip]
    treated: u32,
    #[skip]
    timer: Timer,
}

/// Reads `Users`, and gives the monster plants in it.
fn read_plants(packet: &PacketIn) -> Option<Vec<(i32, bool)>> {
    let mut fields = packet.fields();
    let mut plants = Vec::new();
    for _ in 0..fields.take::<i32>()? {
        // Number, name, motto, figure, place in the room, x, y, height.
        let (id, _, _, figure, ..) =
            fields.take::<(i32, String, String, String, i32, i32, i32, String)>()?;
        let (_, kind) = fields.take::<(i32, i32)>()?;
        match kind {
            // A user: sex, group, score, collectibles and rank.
            1 => {
                fields.take::<(String, i32, i32, String, String, i32, bool, String)>()?;
                fields.take::<(String, Vec<(i32, i32, i32)>, i32, i32)>()?;
            }
            // A pet: the sixth flag says it can be revived, so it is dead.
            2 => {
                fields.take::<(i32, i32, String, i32, bool, bool, bool, bool)>()?;
                let (is_dead, _, _, _) = fields.take::<(bool, bool, i32, String)>()?;
                if figure.split_whitespace().next() == Some(MONSTERPLANT) {
                    plants.push((id, is_dead));
                }
            }
            // A rented bot: sex, owner and skills.
            4 => {
                fields.take::<(String, i32, String, Vec<i16>)>()?;
            }
            _ => {}
        }
    }
    Some(plants)
}

impl Plants {
    fn remember(&mut self, id: i32, is_dead: bool) {
        self.seen.retain(|(seen, _)| *seen != id);
        self.seen.push((id, is_dead));
    }
}

#[events]
impl Events for Plants {
    fn room_left(&mut self) {
        self.running = false;
        self.queue.clear();
        self.timer.stop();
    }

    #[packets(Incoming::Users, Incoming::PetStatusUpdate)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        match packet.name {
            Incoming::Users => {
                for (id, is_dead) in read_plants(packet).unwrap_or_default() {
                    self.remember(id, is_dead);
                }
            }
            // A plant dies or is revived while you are in the room.
            Incoming::PetStatusUpdate => {
                if let Some((_, id, _, _, is_dead)) = packet.read::<(i32, i32, bool, bool, bool)>()
                    && self.seen.iter().any(|(seen, _)| *seen == id)
                {
                    self.remember(id, is_dead);
                }
            }
            _ => {}
        }
    }
}

#[actions]
impl Plants {
    /// Tries to treat every living plant in the room, one per second.
    #[command("tplants")]
    fn treat_plants(&mut self) {
        if self.running {
            return;
        }
        let here: Vec<i32> = Room.pets().iter().map(|pet| pet.id).collect();
        let mut queue: Vec<i32> = self
            .seen
            .iter()
            .filter(|(id, is_dead)| !is_dead && here.contains(id))
            .map(|(id, _)| *id)
            .collect();
        if queue.is_empty() {
            Chat.notice("No live plants found. If you see some, enter the room again");
            return;
        }
        queue.reverse();
        self.queue = queue;
        self.treated = 0;
        self.running = true;
        Chat.notice(format!("Live plants to treat: {}", self.queue.len()));
        self.next_plant();
    }

    fn next_plant(&mut self) {
        if !self.running {
            return;
        }
        if let Some(id) = self.queue.pop() {
            if Room.pets().iter().any(|pet| pet.id == id)
                && self
                    .seen
                    .iter()
                    .any(|(seen, is_dead)| *seen == id && !is_dead)
            {
                Outgoing::RespectPet.send(id);
                self.treated += 1;
            }
            if self.queue.is_empty() {
                self.running = false;
                self.timer.stop();
                Chat.notice(format!("Plants treated: {}", self.treated));
            } else {
                self.timer
                    .after(Duration::from_secs(1), |plants: &mut Self| {
                        plants.next_plant();
                    });
            }
        } else {
            self.running = false;
            self.timer.stop();
            Chat.notice(format!("Plants treated: {}", self.treated));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_monster_plants_are_picked_among_everybody() {
        let mut packet = PacketIn::new(Incoming::Users, Vec::new());
        let unit = |id: i32, figure: &str, kind: i32| {
            (
                id,
                "N".to_owned(),
                String::new(),
                figure.to_owned(),
                (id, 1, 1, "0.0".to_owned()),
                (2, kind),
            )
        };
        let pet = |is_dead: bool| {
            (
                (0, 1, "Pip".to_owned(), 1),
                (false, false, false, false),
                (is_dead, false, 7, "std".to_owned()),
            )
        };
        let user = (
            (
                "m".to_owned(),
                0,
                0,
                String::new(),
                String::new(),
                0,
                false,
                String::new(),
            ),
            (String::new(), vec![(1, 2, 3)], 0, 0),
        );
        packet.write((
            4,
            (unit(1, "hd-1", 1), user),
            (unit(2, "16 0 FFFFFF", 2), pet(false)),
            (unit(3, "0 1 FFFFFF", 2), pet(false)),
            (unit(4, "16 0 FFFFFF", 2), pet(true)),
        ));
        assert_eq!(read_plants(&packet), Some(vec![(2, false), (4, true)]));
    }
}
