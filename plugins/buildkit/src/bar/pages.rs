use plugins::prelude::*;

use super::Way;

const MOST_PAGES: usize = 9;

/// The furni of a slot.
#[saved]
pub struct Entry {
    pub class: String,
    pub name: String,
    pub is_lent: bool,
    /// How it is placed.
    pub look: FurniLook,
}

#[saved]
struct Page {
    name: String,
    slots: Vec<Option<Entry>>,
    /// Whether it has a second row.
    is_expanded: bool,
}

/// The last page that was emptied or deleted, as it was.
#[derive(Debug, Clone, Default, PartialEq)]
struct Lost {
    at: usize,
    page: Page,
    /// Whether the ones after it took its place.
    is_deleted: bool,
}

/// The pages of the bar, and the one that is open.
#[saved]
pub struct Pages {
    all: Vec<Page>,
    open: usize,
    #[skip]
    lost: Option<Lost>,
}

impl Page {
    fn is_empty(&self) -> bool {
        self.name.is_empty() && self.has_nothing()
    }

    fn has_nothing(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }
}

impl Pages {
    /// The slots of a row.
    pub const ROW: usize = 9;
    const MOST_SLOTS: usize = 2 * Self::ROW;

    /// How many slots the open page shows.
    pub fn slots_shown(&self) -> usize {
        if self.is_expanded() { Self::MOST_SLOTS } else { Self::ROW }
    }

    pub fn is_expanded(&self) -> bool {
        self.all.get(self.open).is_some_and(|page| page.is_expanded)
    }

    /// Adds a second row to the open page, or hides it. What it has is kept.
    pub fn expand_or_collapse(&mut self) {
        let page = self.page();
        page.is_expanded = !page.is_expanded;
    }

    fn page(&mut self) -> &mut Page {
        if self.all.len() <= self.open {
            self.all.resize_with(self.open + 1, Page::default);
        }
        &mut self.all[self.open]
    }

    /// The name the player gave to a page.
    pub fn name_of(&self, at: usize) -> Option<&str> {
        self.all.get(at).map(|page| page.name.as_str()).filter(|name| !name.is_empty())
    }

    /// The place of the open page.
    pub fn open(&self) -> usize {
        self.open
    }

    pub fn count(&self) -> usize {
        self.all.len().max(1)
    }

    pub fn rename(&mut self, name: String) {
        self.page().name = name;
    }

    pub fn can_grow(&self) -> bool {
        self.count() < MOST_PAGES
    }

    /// Adds a page after the others, and opens it.
    pub fn add(&mut self) {
        self.page();
        self.all.push(Page::default());
        self.open = self.all.len() - 1;
    }

    pub fn turn_to(&mut self, at: usize) {
        self.open = at.min(self.count() - 1);
    }

    fn beside_open(&self, way: Way) -> Option<usize> {
        match way {
            Way::Back => self.open.checked_sub(1),
            Way::On => Some(self.open + 1).filter(|&at| at < self.all.len()),
        }
    }

    pub fn can_move(&self, way: Way) -> bool {
        self.beside_open(way).is_some()
    }

    /// Changes the open page with the one beside it, and it stays open.
    pub fn move_open(&mut self, way: Way) {
        let Some(to) = self.beside_open(way) else { return };
        self.all.swap(self.open, to);
        // One that was emptied is still there, and what it had goes back to it.
        if let Some(lost) = self.lost.as_mut().filter(|lost| !lost.is_deleted) {
            if lost.at == self.open {
                lost.at = to;
            } else if lost.at == to {
                lost.at = self.open;
            }
        }
        self.open = to;
    }

    pub fn entry(&self, slot: usize) -> Option<&Entry> {
        self.all.get(self.open)?.slots.get(slot)?.as_ref()
    }

    pub fn entry_mut(&mut self, slot: usize) -> Option<&mut Entry> {
        self.all.get_mut(self.open)?.slots.get_mut(slot)?.as_mut()
    }

    pub fn free(&self) -> Option<usize> {
        (0..self.slots_shown()).find(|&slot| self.entry(slot).is_none())
    }

    fn slots(&mut self) -> &mut Vec<Option<Entry>> {
        let slots = &mut self.page().slots;
        slots.resize_with(Self::MOST_SLOTS, || None);
        slots
    }

    pub fn put(&mut self, slot: usize, entry: Entry) {
        self.slots()[slot] = Some(entry);
    }

    pub fn clear(&mut self, slot: usize) {
        self.slots()[slot] = None;
    }

    pub fn swap(&mut self, one: usize, other: usize) {
        self.slots().swap(one, other);
    }

    /// Whether the open page has furni to take off.
    pub fn can_be_emptied(&self) -> bool {
        self.all.get(self.open).is_some_and(|page| !page.has_nothing())
    }

    /// Whether there is something to delete: any page but an only one without furni and without name.
    pub fn can_be_deleted(&self) -> bool {
        self.count() > 1 || self.all.first().is_some_and(|page| !page.is_empty())
    }

    pub fn can_be_undone(&self) -> bool {
        self.lost.is_some()
    }

    /// Takes off every furni of the open page. It keeps its name.
    pub fn empty(&mut self) {
        let (name, is_expanded) = (self.page().name.clone(), self.page().is_expanded);
        let page = std::mem::replace(self.page(), Page { name, is_expanded, ..Page::default() });
        self.lost = Some(Lost { at: self.open, page, is_deleted: false });
    }

    /// Deletes the open page. The ones after it take its place, and there is always one.
    pub fn delete(&mut self) {
        let is_deleted = self.count() > 1;
        let page = if is_deleted { self.all.remove(self.open) } else { std::mem::take(self.page()) };
        self.lost = Some(Lost { at: self.open, page, is_deleted });
        self.open = self.open.min(self.count() - 1);
    }

    /// Brings back the last page that was emptied or deleted, beside the one that is now in its place if that has furni. Whether there was
    /// room for it.
    pub fn undo(&mut self) -> bool {
        let Some(Lost { at, page, is_deleted }) = self.lost.take() else { return false };
        let (at, count) = (at.min(self.all.len()), self.all.len());
        match self.all.get_mut(at) {
            Some(now) if !is_deleted && now.has_nothing() => *now = page,
            _ if count < MOST_PAGES => self.all.insert(at, page),
            _ => {
                self.lost = Some(Lost { at, page, is_deleted });
                return false;
            }
        }
        self.open = at;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(names: &[&str]) -> Pages {
        let mut pages = Pages::default();
        for (at, name) in names.iter().enumerate() {
            if at > 0 {
                pages.add();
            }
            pages.rename((*name).to_owned());
            pages.put(3, Entry { class: format!("chair_{name}"), ..Entry::default() });
        }
        pages
    }

    fn names(pages: &Pages) -> Vec<&str> {
        pages.all.iter().map(|page| page.name.as_str()).collect()
    }

    #[test]
    fn an_emptied_page_keeps_its_name_and_comes_back_whole() {
        let mut pages = with(&["a", "b"]);
        let before = pages.all.clone();
        pages.empty();
        assert_eq!((names(&pages), pages.entry(3), pages.can_be_emptied()), (vec!["a", "b"], None, false));
        assert!(pages.undo() && !pages.can_be_undone());
        assert_eq!(pages.all, before);
    }

    #[test]
    fn a_deleted_page_comes_back_to_its_place() {
        let mut pages = with(&["a", "b", "c"]);
        let before = pages.all.clone();
        pages.turn_to(1);
        pages.delete();
        assert_eq!((names(&pages), pages.name_of(pages.open())), (vec!["a", "c"], Some("c")));
        pages.turn_to(0);
        assert!(pages.undo());
        assert_eq!((&pages.all, pages.name_of(pages.open())), (&before, Some("b")));
        pages.turn_to(2);
        pages.delete();
        assert_eq!(pages.name_of(pages.open()), Some("b"), "the one before is open when it was the last one");
    }

    #[test]
    fn the_open_page_is_moved_with_its_furni_until_the_end() {
        let mut pages = with(&["a", "b", "c"]);
        assert!(pages.can_move(Way::Back) && !pages.can_move(Way::On));
        pages.move_open(Way::On);
        assert_eq!(names(&pages), ["a", "b", "c"], "it is the last one");
        pages.move_open(Way::Back);
        pages.move_open(Way::Back);
        assert_eq!((names(&pages), pages.open()), (vec!["c", "a", "b"], 0));
        assert_eq!(pages.entry(3).map(|entry| entry.class.as_str()), Some("chair_c"));
        assert!(!pages.can_move(Way::Back) && pages.can_move(Way::On));
        assert!(!Pages::default().can_move(Way::On), "there is only one");
    }

    #[test]
    fn what_an_emptied_page_had_goes_back_to_it_after_it_moves() {
        for moved in [1, 0] {
            let mut pages = with(&["a", "b", "c"]);
            pages.turn_to(1);
            pages.empty();
            pages.turn_to(moved);
            pages.move_open(if moved == 1 { Way::Back } else { Way::On });
            assert!(pages.undo());
            assert_eq!((names(&pages), pages.open()), (vec!["b", "a", "c"], 0));
            assert_eq!(pages.entry(3).map(|entry| entry.class.as_str()), Some("chair_b"));
        }
    }

    #[test]
    fn a_page_has_nine_slots_until_it_is_expanded_and_keeps_what_it_hides() {
        let mut pages = Pages::default();
        for slot in 0..Pages::ROW {
            pages.put(slot, Entry::default());
        }
        assert_eq!((pages.slots_shown(), pages.free()), (9, None));
        pages.expand_or_collapse();
        assert_eq!((pages.slots_shown(), pages.free()), (18, Some(9)));
        pages.put(12, Entry::default());
        pages.add();
        assert!(!pages.is_expanded(), "each page has its own");
        pages.turn_to(0);
        pages.expand_or_collapse();
        assert_eq!((pages.slots_shown(), pages.entry(12).is_some()), (9, true));
    }

    #[test]
    fn the_only_page_is_left_as_new() {
        let mut pages = with(&["a"]);
        pages.delete();
        assert_eq!((pages.count(), pages.name_of(pages.open()), pages.can_be_deleted()), (1, None, false));
        assert!(pages.undo() && pages.name_of(pages.open()) == Some("a") && pages.count() == 1);
    }

    #[test]
    fn what_was_done_after_is_not_lost_when_it_is_undone() {
        let mut pages = with(&["a"]);
        pages.empty();
        pages.put(0, Entry { class: "lamp".into(), ..Entry::default() });
        assert!(pages.undo());
        assert_eq!((pages.count(), pages.entry(3).map(|entry| entry.class.as_str())), (2, Some("chair_a")));
        pages.turn_to(1);
        assert_eq!(pages.entry(0).map(|entry| entry.class.as_str()), Some("lamp"));
    }
}
