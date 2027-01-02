use std::collections::{BTreeMap, BTreeSet};

use plugins::prelude::*;

use crate::entry::Entry;
use crate::time::{date_text, day_of_text};
use crate::{legacy, store};

pub const CHUNK: usize = 200;
pub const MOST_BYTES: usize = 6 << 20;
pub const MOST_FILES: usize = 180;
pub const MOST_IN_MEMORY: usize = 6_000;
pub const MOST_NAMES_PER_CHUNK: usize = 30;
const BYTES_AROUND_AN_ENTRY: usize = 120;
const FILES_PER_SAVE: usize = 2;
const INDEX: &str = "index.txt";
const OLD_INDEX: &str = "index.json";
const PREFIX: &str = "log-";
const SUFFIX: &str = ".txt";
const OLD_SUFFIX: &str = ".json";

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

fn named((day, part): ChunkKey, suffix: &str) -> String {
    format!("{PREFIX}{}-{part:03}{suffix}", date_text(day))
}

fn file_of(key: ChunkKey) -> String {
    named(key, SUFFIX)
}

fn old_file_of(key: ChunkKey) -> String {
    named(key, OLD_SUFFIX)
}

fn key_in(file: &str, suffix: &str) -> Option<ChunkKey> {
    let name = file.strip_prefix(PREFIX)?.strip_suffix(suffix)?;
    let (date, part) = name.rsplit_once('-')?;
    Some((day_of_text(date)?, part.parse().ok()?))
}

fn key_of(file: &str) -> Option<ChunkKey> {
    key_in(file, SUFFIX).or_else(|| key_in(file, OLD_SUFFIX))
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
    old_files: BTreeSet<ChunkKey>,
    is_index_unread: bool,
    is_index_stale: bool,
    pub changes: u64,
    pub generation: u64,
    persists: bool,
}

impl Journal {
    pub fn open(persists: bool) -> Self {
        let names = Storage.names();
        let new_files: BTreeSet<ChunkKey> = names.iter().filter_map(|name| key_in(name, SUFFIX)).collect();
        let old_files: BTreeSet<ChunkKey> =
            names.iter().filter_map(|name| key_in(name, OLD_SUFFIX)).filter(|key| !new_files.contains(key)).collect();
        let has_index = names.iter().any(|name| name == INDEX);
        let mut journal = Self { persists, is_index_unread: has_index, is_index_stale: !has_index, ..Self::default() };
        journal.chunks = new_files.union(&old_files).map(|&(day, part)| Chunk { day, part, is_unread: true, ..Chunk::default() }).collect();
        if !has_index {
            journal.to_rebuild = journal.chunks.iter().map(Chunk::key).collect();
        }
        journal.old_files = old_files;
        journal
    }

    fn read_index(&mut self) {
        let mut indexed: BTreeMap<ChunkKey, Chunk> = store::read(INDEX)
            .map(|text| store::read_chunks(&text))
            .unwrap_or_default()
            .into_iter()
            .map(|chunk| (chunk.key(), chunk))
            .collect();
        let last = self.chunks.iter().rfind(|chunk| chunk.is_unread).map(Chunk::key);
        for chunk in self.chunks.iter_mut().filter(|chunk| chunk.is_unread) {
            let key = chunk.key();
            match indexed.remove(&key).filter(|_| !self.old_files.contains(&key)) {
                Some(known) => *chunk = known,
                None => self.to_rebuild.push(key),
            }
        }
        if last.is_some() && self.to_rebuild.last() != last.as_ref() {
            self.to_rebuild.extend(last);
        }
    }

    fn load(&self, key: ChunkKey) -> Option<Vec<Entry>> {
        if self.old_files.contains(&key) {
            return store::read(&old_file_of(key)).and_then(|text| legacy::entries(&text));
        }
        store::read(&file_of(key)).map(|text| store::read_entries(&text))
    }

    fn write(&mut self, key: ChunkKey, entries: &[Entry]) -> bool {
        let is_written = store::write(&file_of(key), &store::write_entries(entries));
        if is_written && self.old_files.remove(&key) {
            Storage.delete(old_file_of(key));
        }
        is_written
    }

    fn delete(&mut self, key: ChunkKey) {
        Storage.delete(file_of(key));
        if self.old_files.remove(&key) {
            Storage.delete(old_file_of(key));
        }
    }

    pub fn has_rebuilds(&self) -> bool {
        self.is_index_unread || !self.to_rebuild.is_empty()
    }

    pub fn rebuild_next(&mut self) {
        if std::mem::take(&mut self.is_index_unread) {
            self.read_index();
            return;
        }
        let Some(key) = self.to_rebuild.pop() else { return };
        let entries = self.load(key).unwrap_or_default();
        if self.persists && self.old_files.contains(&key) {
            self.write(key, &entries);
        }
        let rebuilt = Chunk::of(key, &entries);
        let Some(at) = self.chunks.iter().position(|chunk| chunk.key() == key) else { return };
        if self.chunks[at] != rebuilt {
            self.chunks[at] = rebuilt;
            self.is_index_stale = true;
            self.changes += 1;
        }
        if at + 1 == self.chunks.len() {
            self.cache.insert(key, entries);
        }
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

    pub fn bytes(&self) -> usize {
        self.chunks.iter().map(|chunk| chunk.bytes as usize).sum()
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
        let is_full = |chunk: &Chunk| chunk.day != day || chunk.count as usize >= CHUNK || !self.cache.contains_key(&chunk.key());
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
        if !self.cache.contains_key(&key) {
            let entries = self.load(key)?;
            self.cache.insert(key, entries);
            self.forget_cached_beyond_memory(Some(key));
        }
        self.cache.get(&key).map(Vec::as_slice)
    }

    pub fn save_entries(&mut self) {
        if !self.persists {
            self.unsaved.clear();
            return;
        }
        let keys: Vec<ChunkKey> = self.unsaved.iter().copied().take(FILES_PER_SAVE).collect();
        for key in keys {
            self.unsaved.remove(&key);
            let Some(entries) = self.cache.get(&key) else { continue };
            let entries = entries.clone();
            if !self.write(key, &entries) {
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
        self.delete(oldest.key());
        self.is_index_stale = true;
        self.changes += 1;
    }

    pub fn save_index(&mut self) {
        let is_due = self.persists && !self.has_rebuilds() && std::mem::take(&mut self.is_index_stale);
        if is_due && store::write(INDEX, &store::write_chunks(&self.chunks)) {
            Storage.delete(OLD_INDEX);
        }
    }

    pub fn clear(&mut self) {
        for name in Storage.names().into_iter().filter(|name| key_of(name).is_some() || name == INDEX || name == OLD_INDEX) {
            Storage.delete(name);
        }
        self.chunks.clear();
        self.cache.clear();
        self.unsaved.clear();
        self.to_rebuild.clear();
        self.old_files.clear();
        self.is_index_unread = false;
        self.is_index_stale = false;
        self.changes += 1;
        self.generation += 1;
    }

    fn make_room(&mut self) {
        let is_too_big = |journal: &Self| {
            if journal.persists {
                journal.chunks.len() > MOST_FILES || journal.bytes() > MOST_BYTES
            } else {
                journal.lines() > MOST_IN_MEMORY
            }
        };
        while self.chunks.len() > 1 && is_too_big(self) {
            let oldest = self.chunks.remove(0);
            self.cache.remove(&oldest.key());
            self.unsaved.remove(&oldest.key());
            if self.persists {
                self.delete(oldest.key());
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
