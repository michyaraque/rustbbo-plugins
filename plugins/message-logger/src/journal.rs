use std::collections::{BTreeMap, BTreeSet};

use plugins::prelude::*;

use crate::entry::Entry;
use crate::time::{date_text, day_of_text};

pub const CHUNK: usize = 200;
pub const MOST_BYTES: usize = 6 << 20;
pub const MOST_FILES: usize = 180;
pub const MOST_IN_MEMORY: usize = 6_000;
pub const MOST_NAMES_PER_CHUNK: usize = 30;
const BYTES_AROUND_AN_ENTRY: usize = 120;
const INDEX: &str = "index.json";
const PREFIX: &str = "log-";
const SUFFIX: &str = ".json";

pub type ChunkKey = (i64, u32);

#[saved]
#[derive(Eq)]
pub struct Chunk {
    pub day: i64,
    pub part: u32,
    pub count: u32,
    pub first_at: i64,
    pub last_at: i64,
    pub people: Vec<String>,
    pub rooms: Vec<String>,
    pub bytes: u32,
    pub is_unread: bool,
}

impl Chunk {
    pub fn key(&self) -> ChunkKey {
        (self.day, self.part)
    }

    fn of(key: ChunkKey, entries: &[Entry]) -> Self {
        let mut chunk = Chunk { day: key.0, part: key.1, ..Chunk::default() };
        entries.iter().for_each(|entry| chunk.remember(entry));
        chunk
    }

    fn remember(&mut self, entry: &Entry) {
        if self.count == 0 {
            self.first_at = entry.at;
        }
        self.count += 1;
        self.last_at = entry.at;
        self.bytes += estimated_bytes(entry) as u32;
        for name in [&entry.who, &entry.to].into_iter().filter(|name| !name.is_empty()) {
            let is_known = self.people.iter().any(|known| known.eq_ignore_ascii_case(name));
            if self.people.len() < MOST_NAMES_PER_CHUNK && !is_known {
                self.people.push(name.clone());
            }
        }
        if !entry.room.is_empty() && !self.rooms.contains(&entry.room) {
            self.rooms.push(entry.room.clone());
        }
    }
}

fn file_of((day, part): ChunkKey) -> String {
    format!("{PREFIX}{}-{part:03}{SUFFIX}", date_text(day))
}

fn key_of(file: &str) -> Option<ChunkKey> {
    let name = file.strip_prefix(PREFIX)?.strip_suffix(SUFFIX)?;
    let (date, part) = name.rsplit_once('-')?;
    Some((day_of_text(date)?, part.parse().ok()?))
}

fn estimated_bytes(entry: &Entry) -> usize {
    BYTES_AROUND_AN_ENTRY + entry.who.len() + entry.to.len() + entry.text.len() + entry.room.len() + entry.look.figure.len()
}

#[derive(Default)]
pub struct Journal {
    pub chunks: Vec<Chunk>,
    cache: BTreeMap<ChunkKey, Vec<Entry>>,
    unsaved: BTreeSet<ChunkKey>,
    to_rebuild: Vec<ChunkKey>,
    is_index_stale: bool,
    pub changes: u64,
    pub generation: u64,
    persists: bool,
}

impl Journal {
    pub fn open(persists: bool) -> Self {
        let mut on_disk: Vec<ChunkKey> = Storage.names().iter().filter_map(|name| key_of(name)).collect();
        on_disk.sort_unstable();
        let indexed: BTreeMap<ChunkKey, Chunk> =
            Storage.load::<Vec<Chunk>>(INDEX).unwrap_or_default().into_iter().map(|chunk| (chunk.key(), chunk)).collect();
        let last = on_disk.last().copied();
        let mut journal = Self { persists, ..Self::default() };
        for key in on_disk {
            match indexed.get(&key) {
                Some(chunk) if Some(key) != last => journal.chunks.push(chunk.clone()),
                _ if Some(key) == last => {
                    let entries: Vec<Entry> = Storage.load(file_of(key)).unwrap_or_default();
                    journal.chunks.push(Chunk::of(key, &entries));
                    journal.is_index_stale |= indexed.get(&key) != journal.chunks.last();
                    journal.cache.insert(key, entries);
                }
                _ => {
                    journal.chunks.push(Chunk { day: key.0, part: key.1, is_unread: true, ..Chunk::default() });
                    journal.to_rebuild.push(key);
                }
            }
        }
        journal
    }

    pub fn has_rebuilds(&self) -> bool {
        !self.to_rebuild.is_empty()
    }

    pub fn rebuild_next(&mut self) {
        let Some(key) = self.to_rebuild.pop() else { return };
        let entries: Vec<Entry> = Storage.load(file_of(key)).unwrap_or_default();
        if let Some(chunk) = self.chunks.iter_mut().find(|chunk| chunk.key() == key) {
            *chunk = Chunk::of(key, &entries);
        }
        self.is_index_stale = true;
        self.changes += 1;
    }

    pub fn is_cached(&self, key: ChunkKey) -> bool {
        self.cache.contains_key(&key)
    }

    pub fn cached(&self, key: ChunkKey) -> Option<&[Entry]> {
        self.cache.get(&key).map(Vec::as_slice)
    }

    pub fn persists(&mut self, persists: bool) {
        if persists && !self.persists {
            self.unsaved.extend(self.cache.keys().copied());
            self.is_index_stale = true;
        }
        self.persists = persists;
    }

    pub fn is_dirty(&self) -> bool {
        !self.unsaved.is_empty() || (self.persists && self.is_index_stale) || self.has_rebuilds()
    }

    pub fn lines(&self) -> usize {
        self.chunks.iter().map(|chunk| chunk.count as usize).sum()
    }

    pub fn days(&self) -> BTreeSet<i64> {
        self.chunks.iter().map(|chunk| chunk.day).collect()
    }

    pub fn people_like(&self, lowercase_part: &str, most: usize) -> Vec<String> {
        let mut found: BTreeMap<String, String> = BTreeMap::new();
        for name in self.chunks.iter().rev().flat_map(|chunk| chunk.people.iter()) {
            let lowercase = name.to_lowercase();
            if lowercase.contains(lowercase_part) {
                found.entry(lowercase).or_insert_with(|| name.clone());
                if found.len() >= most {
                    break;
                }
            }
        }
        found.into_values().collect()
    }

    pub fn rooms(&self) -> BTreeSet<&str> {
        self.chunks.iter().flat_map(|chunk| chunk.rooms.iter().map(String::as_str)).collect()
    }

    pub fn add(&mut self, entry: Entry, day: i64) {
        let is_full = |chunk: &Chunk| chunk.day != day || chunk.count as usize >= CHUNK;
        if self.chunks.last().is_none_or(is_full) {
            let part = self.chunks.iter().filter(|chunk| chunk.day == day).map(|chunk| chunk.part + 1).max().unwrap_or(0);
            self.chunks.push(Chunk { day, part, ..Chunk::default() });
            self.cache.insert((day, part), Vec::new());
            self.is_index_stale = true;
        }
        let Some(chunk) = self.chunks.last_mut() else { return };
        chunk.remember(&entry);
        let key = chunk.key();
        self.cache.entry(key).or_default().push(entry);
        self.unsaved.insert(key);
        self.changes += 1;
        self.make_room();
    }

    pub fn entries_of(&mut self, key: ChunkKey) -> Option<&[Entry]> {
        if let std::collections::btree_map::Entry::Vacant(place) = self.cache.entry(key) {
            place.insert(Storage.load(file_of(key))?);
            self.forget_cached_beyond_memory(Some(key));
        }
        self.cache.get(&key).map(Vec::as_slice)
    }

    pub fn save_entries(&mut self) {
        if !self.persists {
            self.unsaved.clear();
            return;
        }
        for key in std::mem::take(&mut self.unsaved) {
            let Some(entries) = self.cache.get(&key) else { continue };
            if !Storage.save(file_of(key), entries) {
                self.unsaved.insert(key);
                self.drop_oldest();
            }
        }
    }

    fn drop_oldest(&mut self) {
        if self.chunks.len() < 2 {
            return;
        }
        let oldest = self.chunks.remove(0);
        self.cache.remove(&oldest.key());
        self.unsaved.remove(&oldest.key());
        Storage.delete(file_of(oldest.key()));
        self.is_index_stale = true;
        self.changes += 1;
    }

    pub fn save_index(&mut self) {
        if self.persists && !self.has_rebuilds() && std::mem::take(&mut self.is_index_stale) {
            Storage.save(INDEX, &self.chunks);
        }
    }

    pub fn clear(&mut self) {
        for name in Storage.names().into_iter().filter(|name| key_of(name).is_some() || name == INDEX) {
            Storage.delete(name);
        }
        self.chunks.clear();
        self.cache.clear();
        self.unsaved.clear();
        self.is_index_stale = false;
        self.changes += 1;
        self.generation += 1;
    }

    fn make_room(&mut self) {
        let is_too_big = |journal: &Self| {
            if journal.persists {
                journal.chunks.len() > MOST_FILES || journal.chunks.iter().map(|chunk| chunk.bytes as usize).sum::<usize>() > MOST_BYTES
            } else {
                journal.lines() > MOST_IN_MEMORY
            }
        };
        while self.chunks.len() > 1 && is_too_big(self) {
            let oldest = self.chunks.remove(0);
            self.cache.remove(&oldest.key());
            self.unsaved.remove(&oldest.key());
            if self.persists {
                Storage.delete(file_of(oldest.key()));
            }
            self.is_index_stale = true;
        }
        self.forget_cached_beyond_memory(None);
    }

    fn forget_cached_beyond_memory(&mut self, keep: Option<ChunkKey>) {
        if !self.persists {
            return;
        }
        let last = self.chunks.last().map(Chunk::key);
        while self.cache.values().map(Vec::len).sum::<usize>() > MOST_IN_MEMORY {
            let removable = self.cache.keys().copied().find(|key| Some(*key) != last && Some(*key) != keep && !self.unsaved.contains(key));
            let Some(key) = removable else { break };
            self.cache.remove(&key);
        }
    }
}
