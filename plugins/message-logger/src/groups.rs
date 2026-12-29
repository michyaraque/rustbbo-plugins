use crate::entry::Entry;
use crate::journal::ChunkKey;
use crate::time::LocalTime;

pub type Spot = (ChunkKey, usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block<'a> {
    Day(i64),
    Room(&'a str),
    Line { spot: Spot, entry: &'a Entry },
}

pub fn blocks<'a>(entries: impl IntoIterator<Item = (Spot, &'a Entry)>, local: &LocalTime) -> Vec<Block<'a>> {
    let mut blocks: Vec<Block<'a>> = Vec::new();
    let mut last: Option<&'a Entry> = None;
    for (spot, entry) in entries {
        let day = local.day(entry.at);
        let is_new_day = last.is_none_or(|previous| local.day(previous.at) != day);
        if is_new_day {
            blocks.push(Block::Day(day));
        }
        let is_new_room = is_new_day || last.is_some_and(|previous| previous.room != entry.room);
        if is_new_room && !entry.room.is_empty() && !entry.kind.is_arrival() {
            blocks.push(Block::Room(&entry.room));
        }
        blocks.push(Block::Line { spot, entry });
        last = Some(entry);
    }
    blocks
}
