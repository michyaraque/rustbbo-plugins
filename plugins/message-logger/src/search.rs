use crate::entry::Entry;
use crate::journal::{ChunkKey, Journal};
use crate::query::{Prepared, Query};
use crate::time::LocalTime;

pub const MOST_HITS: usize = 10_000;
const LINES_PER_STEP: usize = 600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub key: ChunkKey,
    pub index: usize,
    pub entry: Entry,
}

#[derive(Default)]
pub struct Search {
    query: Option<Query>,
    prepared: Prepared,
    generation: u64,
    today: i64,
    newest_seen: Option<(ChunkKey, usize)>,
    to_read: Vec<ChunkKey>,
    files: usize,
    pub hits: Vec<Hit>,
    pub is_capped: bool,
    pub arrived: usize,
}

impl Search {
    pub fn follow(&mut self, query: &Query, journal: &Journal, local: &LocalTime) {
        let is_same = self.query.as_ref() == Some(query) && self.generation == journal.generation && self.today == local.today;
        if is_same {
            return;
        }
        self.query = Some(query.clone());
        self.prepared = query.prepare(local);
        self.generation = journal.generation;
        self.today = local.today;
        self.hits.clear();
        self.is_capped = false;
        self.arrived = 0;
        self.newest_seen = journal.chunks.last().map(|chunk| (chunk.key(), chunk.count as usize));
        self.to_read = journal.chunks.iter().filter(|chunk| self.prepared.may_be_in(chunk)).map(|chunk| chunk.key()).collect();
        self.files = self.to_read.len();
    }

    pub fn is_reading(&self) -> bool {
        !self.to_read.is_empty()
    }

    pub fn progress(&self) -> Option<(usize, usize)> {
        self.is_reading().then(|| (self.files - self.to_read.len(), self.files))
    }

    pub fn step(&mut self, journal: &mut Journal, local: &LocalTime, files_to_open: usize) {
        self.catch_up(journal, local);
        let (mut files_left, mut lines_left) = (files_to_open, LINES_PER_STEP);
        while let Some(&key) = self.to_read.last() {
            if !journal.is_cached(key) {
                if files_left == 0 {
                    return;
                }
                files_left -= 1;
            }
            let Some(entries) = journal.entries_of(key) else {
                self.to_read.pop();
                continue;
            };
            if lines_left < entries.len() && lines_left < LINES_PER_STEP {
                return;
            }
            lines_left = lines_left.saturating_sub(entries.len());
            self.to_read.pop();
            let limit = match self.newest_seen {
                Some((newest, count)) if newest == key => count.min(entries.len()),
                _ => entries.len(),
            };
            for (index, entry) in entries[..limit].iter().enumerate().rev() {
                if self.prepared.matches(entry, local) {
                    self.hits.push(Hit { key, index, entry: entry.clone() });
                    if self.hits.len() >= MOST_HITS {
                        self.is_capped = true;
                        self.to_read.clear();
                        return;
                    }
                }
            }
        }
    }

    fn catch_up(&mut self, journal: &Journal, local: &LocalTime) {
        let Some((seen_key, seen_count)) = self.newest_seen else {
            self.newest_seen = journal.chunks.first().map(|chunk| (chunk.key(), 0));
            return;
        };
        let mut fresh = Vec::new();
        for chunk in journal.chunks.iter().filter(|chunk| chunk.key() >= seen_key) {
            let key = chunk.key();
            let Some(entries) = journal.cached(key) else { continue };
            let from = if key == seen_key { seen_count } else { 0 };
            for (index, entry) in entries.iter().enumerate().skip(from) {
                if self.prepared.matches(entry, local) {
                    fresh.push(Hit { key, index, entry: entry.clone() });
                }
            }
            self.newest_seen = Some((key, entries.len()));
        }
        if !fresh.is_empty() {
            self.arrived += fresh.len();
            fresh.reverse();
            fresh.append(&mut self.hits);
            fresh.truncate(MOST_HITS);
            self.hits = fresh;
        }
    }
}
