//! The presets that are saved, in folders. A plugin can have 200 files, so several presets share one.

use std::collections::{BTreeMap, BTreeSet};

use plugins::prelude::*;
use serde::{Deserialize, Serialize};

use crate::files;
use crate::format::Preset;
use crate::script::Hand;

pub const INDEX: &str = "presets.bin";
/// The list begins with this and its version. Raise it with each change of `Library` or `Entry`, and read the ones of before too.
const MARK: &[u8] = b"presets";
const VERSION: u8 = 1;
/// The presets share a file until it has these bytes. Taking them from the client is work for each byte, and it has an end.
const LARGEST_FILE: usize = 30_000;
/// The client keeps 200 files, so with this many the next ones are larger.
const MANY_FILES: usize = 120;
const LARGEST_OF_MANY: usize = 120_000;
/// For so many bytes that are taken from the client there is a rest.
const READ_AT_ONCE: usize = 6_000;
const MANY_FURNI: usize = 1_000;
/// A few wired can have long texts.
const MANY_BYTES: usize = 20_000;
const RESTS_BEFORE_LONG: usize = 20;
const DEEPEST: usize = 8;
const LONGEST_NAME: usize = 80;
const BETWEEN: char = '/';

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// Its folders and its title: `Games/Mazes/Small`.
    pub name: String,
    pub number: u32,
    /// The number of the file where it is, and its bytes there.
    pub file: u32,
    pub packed: usize,
    pub furni: usize,
    pub wired: usize,
    /// Its tiles from left to right and from back to front.
    pub width: i32,
    pub length: i32,
    /// The bytes it has as a text, as other tools keep it.
    pub bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Library {
    pub entries: Vec<Entry>,
    pub folders: BTreeSet<String>,
    /// The files with presets that were left for it, each with its title. They are only read when they are chosen.
    #[serde(skip)]
    pub left: Vec<(String, String)>,
    /// Whether there is a list that cannot be read. It is put aside before a new one takes its place.
    #[serde(skip)]
    pub is_unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Row {
    Folder {
        name: String,
        depth: usize,
        count: usize,
        is_open: bool,
    },
    Preset {
        index: usize,
        depth: usize,
    },
    /// One that was left for it.
    Left {
        index: usize,
    },
}

pub fn split(name: &str) -> (&str, &str) {
    name.rsplit_once(BETWEEN).unwrap_or(("", name))
}

pub fn within(folder: &str, title: &str) -> String {
    if folder.is_empty() { title.to_owned() } else { format!("{folder}{BETWEEN}{title}") }
}

/// The parts of a name without the spaces around them. Nothing when one of them is empty.
pub fn tidy(name: &str) -> Option<String> {
    let parts: Vec<&str> = name.split(BETWEEN).map(str::trim).collect();
    let is_good = |part: &&str| !part.is_empty() && !part.chars().any(char::is_control);
    let is_whole = parts.iter().all(is_good) && parts.len() <= DEEPEST && name.chars().count() <= LONGEST_NAME;
    is_whole.then(|| parts.join("/"))
}

fn is_same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

fn is_inside(folder: &str, parent: &str) -> bool {
    folder.strip_prefix(parent).is_some_and(|rest| rest.is_empty() || rest.starts_with(BETWEEN))
}

pub fn parents(folder: &str) -> impl Iterator<Item = &str> {
    let ends = folder.match_indices(BETWEEN).map(|(at, _)| at).chain((!folder.is_empty()).then_some(folder.len()));
    ends.map(|end| &folder[..end])
}

pub fn file_named(file: u32) -> String {
    format!("presets-{file}.bin")
}

/// The presets of a file: the number and the bytes of each one.
fn parts(mut rest: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    std::iter::from_fn(move || {
        let (&[a, b, c, d, e, f, g, h], body) = rest.split_first_chunk::<8>()?;
        let (number, length) = (u32::from_le_bytes([a, b, c, d]), u32::from_le_bytes([e, f, g, h]) as usize);
        let (own, others) = body.split_at_checked(length)?;
        rest = others;
        Some((number, own))
    })
}

/// Where a preset is kept, to take it from there later.
#[derive(Debug, Clone, Copy)]
pub struct Shelved {
    number: u32,
    file: u32,
    is_long: bool,
}

impl Shelved {
    /// With the length of its whole file.
    fn read(self) -> Option<(Vec<u8>, usize)> {
        let bytes = files::read(&file_named(self.file))?;
        let own = parts(&bytes).find(|(number, _)| *number == self.number).map(|(_, own)| own.to_vec())?;
        Some((own, bytes.len()))
    }

    /// The preset as it is kept. Only taking a long one from the client is much work, so it does nothing else around it.
    pub async fn take(self, hand: &Hand) -> Option<Vec<u8>> {
        if self.is_long {
            hand.rest_after(RESTS_BEFORE_LONG).await;
        }
        let (own, length) = self.read()?;
        hand.rest_after(length / READ_AT_ONCE).await;
        Some(own)
    }
}

/// Nothing when it is broken: to write it again would lose the presets that were not read.
fn read_file(name: &str) -> Option<Vec<(u32, Vec<u8>)>> {
    let bytes = files::read(name).unwrap_or_default();
    let presets: Vec<_> = parts(&bytes).map(|(number, own)| (number, own.to_vec())).collect();
    let length: usize = presets.iter().map(|(_, own)| 8 + own.len()).sum();
    (length == bytes.len()).then_some(presets)
}

fn write_file(name: &str, presets: &[(u32, Vec<u8>)]) -> bool {
    if presets.is_empty() {
        Storage.delete(name);
        return true;
    }
    let mut bytes = Vec::new();
    for (number, own) in presets {
        bytes.extend(number.to_le_bytes());
        bytes.extend((own.len() as u32).to_le_bytes());
        bytes.extend(own);
    }
    files::write(name, &bytes)
}

fn remove(file: u32, number: u32) {
    let Some(mut presets) = read_file(&file_named(file)) else { return };
    presets.retain(|(other, _)| *other != number);
    write_file(&file_named(file), &presets);
}

fn read_list(bytes: &[u8]) -> Option<Library> {
    let list = match bytes.strip_prefix(MARK) {
        Some([VERSION, list @ ..]) => list,
        Some(_) => return None,
        // The first builds wrote no version.
        None => bytes,
    };
    postcard::take_from_bytes(list).ok().filter(|(_, rest)| rest.is_empty()).map(|(library, _)| library)
}

/// Keeps a list that cannot be read under another name. It says whether there was room.
fn put_aside() -> bool {
    let (Some(list), names) = (files::read(INDEX), Storage.names()) else { return false };
    let mut free = (1..).map(|number| format!("presets-unread-{number}.bin")).filter(|name| !names.contains(name));
    free.next().is_some_and(|name| files::write(&name, &list))
}

impl Library {
    pub fn open() -> Self {
        if !Storage.names().iter().any(|name| name == INDEX) {
            return Self::default();
        }
        let list = files::read(INDEX).and_then(|bytes| read_list(&bytes));
        list.unwrap_or_else(|| Self { is_unread: true, ..Self::default() })
    }

    /// Reads the stored pack file back from storage and verifies that the exact packed bytes for `name` are present.
    pub fn verify_stored(&self, name: &str, expected: &[u8]) -> bool {
        let Some(entry) = self.entry(name) else { return false };
        let Some(presets) = read_file(&file_named(entry.file)) else { return false };
        presets.iter().any(|(number, bytes)| *number == entry.number && bytes.as_slice() == expected)
    }

    /// Puts the list that cannot be read aside, the first time that something changes.
    fn can_change(&mut self) -> bool {
        self.is_unread = self.is_unread && !put_aside();
        !self.is_unread
    }

    /// Without room for the list, it is again as it is stored, so what is seen is what there will be the next time.
    fn keep(&mut self) -> bool {
        self.entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
        if !self.can_change() {
            return false;
        }
        let list = [MARK, &[VERSION]].concat();
        let is_kept = postcard::to_extend(self, list).is_ok_and(|bytes| files::write(INDEX, &bytes));
        if !is_kept {
            *self = Self { left: std::mem::take(&mut self.left), ..Self::open() };
        }
        is_kept
    }

    fn free_number(&self) -> u32 {
        let taken: BTreeSet<u32> = self.entries.iter().map(|entry| entry.number).collect();
        (0..).find(|number| !taken.contains(number)).unwrap_or_default()
    }

    /// The first file with room for so many bytes more. The ones that the list does not know have presets of another list.
    fn free_file(&self, packed: usize) -> u32 {
        let kept: BTreeSet<String> = Storage.names().into_iter().collect();
        let mut taken: BTreeMap<u32, usize> = BTreeMap::new();
        self.entries.iter().for_each(|entry| *taken.entry(entry.file).or_default() += entry.packed);
        let largest = if taken.len() < MANY_FILES { LARGEST_FILE } else { LARGEST_OF_MANY };
        let has_room = |file: &u32| match taken.get(file) {
            Some(bytes) => bytes + packed <= largest && read_file(&file_named(*file)).is_some(),
            None => !kept.contains(&file_named(*file)),
        };
        (0..).find(has_room).unwrap_or_default()
    }

    pub fn entry(&self, name: &str) -> Option<&Entry> {
        // The window asks for the chosen one each time that it is drawn, and small letters take long for many names.
        self.entries.iter().find(|entry| entry.name == name).or_else(|| {
            let name = name.to_lowercase();
            self.entries.iter().find(|entry| entry.name.to_lowercase() == name)
        })
    }

    /// The one that a new preset with this name takes the place of: the one with the same name, or the one with the same title in
    /// another folder when no folder is written.
    pub fn replaced_by(&self, written: &str, chosen: Option<&str>) -> Option<&Entry> {
        self.entry(written).or_else(|| {
            let is_twin = |entry: &&Entry| !written.contains(BETWEEN) && is_same(split(&entry.name).1, written);
            let mut twins = self.entries.iter().filter(is_twin);
            twins.clone().find(|entry| Some(entry.name.as_str()) == chosen).or_else(|| twins.next())
        })
    }

    fn known_folder(&self, folder: &str) -> Option<&String> {
        self.folders.iter().find(|known| is_same(known, folder))
    }

    pub fn destination(&self, written: &str, chosen: Option<&str>) -> String {
        if let Some(replaced) = self.replaced_by(written, chosen) {
            return replaced.name.clone();
        }
        let (folder, title) = split(written);
        within(self.known_folder(folder).map_or(folder, String::as_str), title)
    }

    /// This name, or with a number when there is already one with it.
    pub fn free_name(&self, name: &str) -> String {
        let others = (2..).map(|number| format!("{name} {number}"));
        let mut names = std::iter::once(name.to_owned()).chain(others);
        names.find(|name| self.entry(name).is_none()).unwrap_or_default()
    }

    fn add_folder(&mut self, folder: &str) {
        self.folders.extend(parents(folder).map(str::to_owned));
    }

    /// Whether there was room for it.
    pub fn write(&mut self, name: &str, preset: &Preset, packed: Vec<u8>, bytes: u64) -> bool {
        if !self.can_change() {
            return false;
        }
        let before = self.entry(name).map(|entry| (entry.number, entry.file));
        let number = before.map_or_else(|| self.free_number(), |(number, _)| number);
        let (file, size) = (self.free_file(packed.len()), packed.len());
        let mut presets = read_file(&file_named(file)).unwrap_or_default();
        presets.retain(|(other, _)| *other != number);
        presets.push((number, packed));
        if !write_file(&file_named(file), &presets) {
            return false;
        }
        let (width, length) = preset.size();
        let (furni, wired) = (preset.furni.len() + preset.walls.len(), preset.count_wired());
        self.entries.retain(|entry| entry.number != number);
        self.entries.push(Entry { name: name.to_owned(), number, file, packed: size, furni, wired, width, length, bytes });
        self.add_folder(split(name).0);
        let is_kept = self.keep();
        // Of the two copies, only the one that the list knows stays.
        match before.map(|(_, old)| old) {
            Some(old) if old == file => {}
            Some(old) if is_kept => remove(old, number),
            _ if !is_kept => remove(file, number),
            _ => {}
        }
        is_kept
    }

    /// Where a preset is kept.
    pub fn shelved(&self, name: &str) -> Option<Shelved> {
        self.entry(name).map(|entry| Shelved {
            number: entry.number,
            file: entry.file,
            is_long: entry.furni > MANY_FURNI || entry.packed > MANY_BYTES,
        })
    }

    #[cfg(test)]
    pub fn packed(&self, name: &str) -> Option<Vec<u8>> {
        self.shelved(name)?.read().map(|(own, _)| own)
    }

    /// Whether it has the new name now. Another preset with that name stays, and this one too.
    pub fn rename(&mut self, name: &str, new: &str) -> bool {
        let Some(number) = self.entry(name).map(|entry| entry.number) else { return false };
        if self.entry(new).is_some_and(|other| other.number != number) {
            return false;
        }
        let (folder, title) = split(new);
        let folder = self.known_folder(folder).cloned().unwrap_or_else(|| folder.to_owned());
        self.add_folder(&folder);
        for entry in self.entries.iter_mut().filter(|entry| entry.number == number) {
            entry.name = within(&folder, title);
        }
        self.keep()
    }

    pub fn delete(&mut self, name: &str) {
        let Some((number, file)) = self.entry(name).map(|entry| (entry.number, entry.file)) else { return };
        self.entries.retain(|entry| entry.number != number);
        if self.keep() {
            remove(file, number);
        }
    }

    /// Only an empty one: its presets are never deleted with it.
    pub fn delete_folder(&mut self, folder: &str) {
        if self.count(folder) == 0 {
            self.folders.retain(|other| !is_inside(other, folder));
            self.keep();
        }
    }

    pub fn count(&self, folder: &str) -> usize {
        self.entries.iter().filter(|entry| is_inside(split(&entry.name).0, folder)).count()
    }

    fn grow(&self, rows: &mut Vec<Row>, parent: &str, depth: usize, open: &BTreeSet<String>) {
        for folder in self.folders.iter().filter(|folder| split(folder).0 == parent) {
            let (count, is_open) = (self.count(folder), open.contains(folder));
            rows.push(Row::Folder { name: folder.clone(), depth, count, is_open });
            if is_open {
                self.grow(rows, folder, depth + 1, open);
            }
        }
        let inside = self.entries.iter().enumerate().filter(|(_, entry)| split(&entry.name).0 == parent);
        rows.extend(inside.map(|(index, _)| Row::Preset { index, depth }));
    }

    /// What the list shows: the folders with what is inside of the open ones, or what has the words that are searched.
    pub fn rows(&self, open: &BTreeSet<String>, words: &str) -> Vec<Row> {
        let words = words.trim().to_lowercase();
        if !words.is_empty() {
            let has_all = |name: &str| words.split_whitespace().all(|word| name.contains(word));
            let found = self.entries.iter().enumerate().filter(|(_, entry)| has_all(&entry.name.to_lowercase()));
            let rows = found.map(|(index, _)| Row::Preset { index, depth: 0 }).collect();
            return self.with_left(rows, has_all);
        }
        let mut rows = Vec::new();
        self.grow(&mut rows, "", 0, open);
        self.with_left(rows, |_| true)
    }

    /// With the files that were left for it among the presets without a folder, each one in its place.
    fn with_left(&self, mut rows: Vec<Row>, is_shown: impl Fn(&str) -> bool) -> Vec<Row> {
        let first = rows.iter().rposition(|row| matches!(row, Row::Folder { .. } | Row::Preset { depth: 1.., .. }));
        let mut presets = rows.split_off(first.map_or(0, |last| last + 1));
        let left = self.left.iter().enumerate().filter(|(_, (_, title))| is_shown(&title.to_lowercase()));
        presets.extend(left.map(|(index, _)| Row::Left { index }));
        presets.sort_by_cached_key(|row| self.name_of(row).unwrap_or_default().to_lowercase());
        rows.extend(presets);
        rows
    }

    pub fn name_of<'a>(&'a self, row: &'a Row) -> Option<&'a str> {
        match row {
            Row::Folder { name, .. } => Some(name),
            Row::Preset { index, .. } => self.entries.get(*index).map(|entry| entry.name.as_str()),
            Row::Left { index } => self.left.get(*index).map(|(_, title)| title.as_str()),
        }
    }
}

#[cfg(test)]
pub mod tests {
    use plugins::testing::Client;

    use super::*;
    use crate::Presets;
    use crate::format::PresetFurni;
    use crate::pack::{pack_now, unpack};
    use crate::script::tests::finish;

    pub fn put(library: &mut Library, name: &str, preset: &Preset) -> bool {
        library.write(name, preset, pack_now(preset), 9)
    }

    pub fn read(library: &Library, name: &str) -> Option<Preset> {
        let packed = library.packed(name)?;
        finish(|hand| async move { unpack(&hand, &packed).await })
    }

    fn preset(class: &str, count: i32) -> Preset {
        let one = |id| PresetFurni { id, name: format!("{class}[{}]", id - 1), class_name: class.into(), ..PresetFurni::default() };
        Preset { furni: (1..=count).map(one).collect(), ..Preset::default() }
    }

    #[test]
    fn many_presets_share_a_few_files_and_each_one_comes_back() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        for number in 0..60 {
            assert!(put(&mut library, &format!("Games/{number}"), &preset("chair", number + 1)));
        }
        assert_eq!(Storage.names().len(), 2, "one file and the list");
        library.delete("Games/7");
        assert!(put(&mut library, "New", &preset("lamp", 3)) && put(&mut library, "games/8", &preset("lamp", 2)));
        let library = Library::open();
        assert_eq!((library.entries.len(), read(&library, "Games/7")), (60, None));
        assert_eq!(read(&library, "new"), Some(preset("lamp", 3)));
        assert_eq!(read(&library, "Games/8"), Some(preset("lamp", 2)));
        assert_eq!(read(&library, "Games/59"), Some(preset("chair", 60)));
    }

    /// Every file with its bytes, but the list.
    fn kept() -> BTreeMap<String, Vec<u8>> {
        let names = Storage.names().into_iter().filter(|name| name != INDEX);
        names.map(|name| (name.clone(), Storage.read_bytes(&name).unwrap())).collect()
    }

    #[test]
    fn no_preset_is_lost_with_a_list_that_cannot_be_read() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        assert!(put(&mut library, "One", &preset("chair", 1)) && put(&mut library, "Two", &preset("lamp", 2)));
        let (list, before) = (Storage.read_bytes(INDEX).unwrap(), kept());
        let newer = [&list[..7], &[list[7] + 1], &list[8..], b"more"].concat();
        for broken in [newer, list[..list.len() - 1].to_vec(), b"hello".to_vec(), Vec::new()] {
            Storage.write_bytes(INDEX, &broken);
            let mut library = Library::open();
            assert!(library.entries.is_empty());
            assert!(put(&mut library, "New", &preset("sofa", 3)) && put(&mut library, "Other", &preset("sofa", 4)));
            library.delete("Other");
            let after = kept();
            assert!(before.iter().all(|(name, bytes)| after.get(name) == Some(bytes)), "what was there is the same");
            assert!(after.values().any(|bytes| *bytes == broken), "the old list is kept too");
            assert_eq!(read(&Library::open(), "New"), Some(preset("sofa", 3)));
        }
        Storage.write_bytes(INDEX, &list);
        assert_eq!(read(&Library::open(), "Two"), Some(preset("lamp", 2)));
    }

    #[test]
    fn a_file_that_is_broken_is_left_as_it_is() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        assert!(put(&mut library, "One", &preset("chair", 1)) && put(&mut library, "Two", &preset("lamp", 2)));
        let bytes = Storage.read_bytes(file_named(0)).unwrap();
        Storage.write_bytes(file_named(0), &bytes[..bytes.len() - 1]);
        let before = kept();
        assert!(put(&mut library, "New", &preset("sofa", 3)));
        library.delete("One");
        assert_eq!(kept().get(&file_named(0)), before.get(&file_named(0)));
        assert_eq!(read(&library, "New"), Some(preset("sofa", 3)));
    }

    #[test]
    fn the_list_of_the_first_builds_is_read() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        assert!(put(&mut library, "Games/One", &preset("chair", 1)));
        Storage.write_bytes(INDEX, &postcard::to_allocvec(&library).unwrap());
        assert_eq!(Library::open(), library);
    }

    #[test]
    fn without_room_for_the_list_it_stays_as_it_is_stored() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        assert!(library.write("One", &preset("chair", 1), vec![7; 25_000], 9));
        let long = "a long name ".repeat(6);
        let used: usize = Storage.names().iter().filter_map(|name| Storage.read_bytes(name)).map(|bytes| bytes.len()).sum();
        assert!(Storage.write_bytes("other", &vec![0; plugins::files::LARGEST - used - 20_010]));
        let before = library.clone();
        assert!(!library.write(&long, &preset("sofa", 1), vec![8; 19_990], 9), "there is room for the preset and not for its name");
        assert!(Storage.write_bytes("more", &vec![0; 20_000]) && !library.rename("One", &long));
        assert_eq!((&library, Library::open()), (&before, before.clone()));
        assert_eq!(library.packed("One").map(|own| own.len()), Some(25_000));
        assert_eq!(Storage.names(), ["more", "other", "presets-0.bin", INDEX]);
    }

    #[test]
    fn a_file_never_has_too_much() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        let large = |library: &mut Library, name: &str, size: usize| library.write(name, &preset("chair", 1), vec![7; size], 9);
        for name in ["One", "Two", "Three"] {
            assert!(large(&mut library, name, 14_000));
        }
        let files = |library: &Library| ["One", "Two", "Three"].map(|name| library.entry(name).map(|entry| entry.file));
        assert_eq!(files(&library), [Some(0), Some(0), Some(1)]);
        assert!(large(&mut library, "One", 20_000));
        assert_eq!(files(&library), [Some(2), Some(0), Some(1)]);
        assert_eq!(library.packed("One"), Some(vec![7; 20_000]));
        assert_eq!((library.packed("Two").map(|own| own.len()), read_file("presets-0.bin").map(|all| all.len())), (Some(14_000), Some(1)));
        assert!(large(&mut library, "Four", 900_000) && large(&mut library, "Four", 10));
        assert_eq!(library.entry("Four").map(|entry| entry.file), Some(0));
        assert_eq!(Storage.names().len(), 4, "the file that was left empty is gone");
    }

    #[test]
    fn a_preset_changes_its_name_and_its_folder_without_losing_another() {
        let _client = Client::with(Presets::default());
        let mut library = Library::open();
        for name in ["Games/Mazes/One", "Two"] {
            put(&mut library, name, &preset(name, 1));
        }
        assert!(!library.rename("Two", "games/mazes/one") && library.rename("Two", "games/Three"));
        assert_eq!(read(&library, "Games/Three"), Some(preset("Two", 1)));
        library.delete_folder("Games");
        assert!(library.folders.contains("Games"), "it is not empty");
        assert_eq!(library.destination("one", None), "Games/Mazes/One");
        assert_eq!(library.destination("games/mazes/four", None), "Games/Mazes/four");
        assert_eq!(library.destination("four", None), "four");
        library.delete("Games/Mazes/One");
        library.delete_folder("Games/Mazes");
        assert_eq!(library.folders, BTreeSet::from(["Games".to_owned()]));
    }

    #[test]
    fn each_folder_shows_what_is_inside_only_while_it_is_open() {
        let entry = |name: &str| Entry { name: name.into(), ..Entry::default() };
        let entries = ["Games/Mazes/One", "Games/Two", "Zero"].map(entry).to_vec();
        let library = Library { entries, folders: ["Games", "Games/Mazes"].map(str::to_owned).into(), ..Library::default() };
        let folder = |name: &str, depth, count, is_open| Row::Folder { name: name.into(), depth, count, is_open };
        assert_eq!(library.rows(&BTreeSet::new(), ""), [folder("Games", 0, 2, false), Row::Preset { index: 2, depth: 0 }]);
        let open = library.rows(&["Games".to_owned()].into(), "");
        assert_eq!(open[1..3], [folder("Games/Mazes", 1, 1, false), Row::Preset { index: 1, depth: 1 }]);
        assert_eq!(library.rows(&BTreeSet::new(), " MAZ "), [Row::Preset { index: 0, depth: 0 }]);
    }

    #[test]
    fn a_name_has_no_empty_parts() {
        assert_eq!(tidy(" Games / Two "), Some("Games/Two".into()));
        for name in ["", " ", "/a", "a/", "a//b", "a\nb", "a/b/c/d/e/f/g/h/i"] {
            assert_eq!(tidy(name), None, "{name}");
        }
    }
}
