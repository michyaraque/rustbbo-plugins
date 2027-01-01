use plugins::prelude::*;

use crate::script::{Note, Weight};

/// What does not fit any more goes away from the beginning.
const MOST_LINES: usize = 6_000;
/// A log goes in several files: to write a long one again and again would be too much work.
const LINES_IN_A_FILE: usize = 300;
/// How many lines can be lost when the client stops the plugin.
const UNSAVED: usize = 50;
/// How many files with a log are kept across runs (files of the current run are never pruned).
const MOST_FILES: usize = 60;
const FILE: &str = "log-";
const EXTENSION: &str = ".txt";

pub const MIN_LETTERS: u32 = 8;
pub const DEFAULT_LETTERS: u32 = 9;
pub const MAX_LETTERS: u32 = 12;

#[derive(Debug, Hash)]
pub struct Line {
    pub weight: Weight,
    pub text: String,
}

/// What happened in the last building, line by line.
#[derive(Debug, Default)]
pub struct Journal {
    lines: Vec<Line>,
    /// How many went away from the beginning.
    gone: usize,
    /// When it began, for the names of its files, and which of them is being written.
    begun: String,
    file: usize,
    /// What the last file has, and how many lines are not written yet.
    text: String,
    in_file: usize,
    unsaved: usize,
}

impl Journal {
    pub fn add(&mut self, note: &Note) {
        let time = Clock.now();
        let text = Hotel.translate(&note.text);
        let sign = match note.weight {
            Weight::Title => "== ",
            Weight::Line => "",
            Weight::Detail => "  ",
            Weight::Trouble => "! ",
        };
        let line = format!("{:02}:{:02}:{:02}  {sign}{text}", time.hour, time.minute, time.second);
        if self.begun.is_empty() {
            let (day, hour) = (format!("{:04}-{:02}-{:02}", time.year, time.month, time.day), [time.hour, time.minute, time.second]);
            self.begun = format!("{day}-{:02}.{:02}.{:02}", hour[0], hour[1], hour[2]);
        }
        self.text += &line;
        self.text += "\r\n";
        (self.in_file, self.unsaved) = (self.in_file + 1, self.unsaved + 1);
        if self.unsaved >= UNSAVED {
            self.save();
        }
        if self.in_file >= LINES_IN_A_FILE {
            self.text.clear();
            (self.file, self.in_file) = (self.file + 1, 0);
        }
        if self.lines.len() >= MOST_LINES {
            self.gone += self.lines.drain(..MOST_LINES / 4).len();
        }
        self.lines.push(Line { weight: note.weight, text: line });
    }

    /// How many lines there have been.
    pub fn count(&self) -> usize {
        self.gone + self.lines.len()
    }

    /// The last ones of the first `end`, and no more than `most`.
    pub fn before(&self, end: usize, most: usize) -> &[Line] {
        let end = end.saturating_sub(self.gone).min(self.lines.len());
        &self.lines[end.saturating_sub(most)..end]
    }

    /// Lines up to `end`, optionally filtered to titles (`==`) and troubles (`!`).
    pub fn view(&self, end: usize, most: usize, only_errors: bool) -> Vec<&Line> {
        let slice = self.before(end, most);
        if !only_errors {
            return slice.iter().collect();
        }
        slice.iter().filter(|line| matches!(line.weight, Weight::Trouble | Weight::Title)).collect()
    }

    /// Joins the full (or error-filtered) log for clipboard copy.
    pub fn export_text(&self, only_errors: bool) -> (String, usize) {
        let lines = self.view(self.count(), MOST_LINES, only_errors);
        let count = lines.len();
        let text = lines.into_iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\r\n");
        (text, count)
    }

    /// Writes what is not written yet, and deletes the oldest files.
    pub fn save(&mut self) {
        if std::mem::take(&mut self.unsaved) == 0 {
            return;
        }
        let name = format!("{FILE}{}-{:02}{EXTENSION}", self.begun, self.file + 1);
        if self.in_file <= UNSAVED {
            let current_prefix = format!("{FILE}{}-", self.begun);
            let is_old_log = |other: &String| {
                other.starts_with(FILE) && other.ends_with(EXTENSION) && !other.starts_with(&current_prefix)
            };
            let mut names: Vec<String> = Storage.names().into_iter().filter(is_old_log).collect();
            names.sort();
            let extra = (names.len() + self.file + 1).saturating_sub(MOST_FILES);
            names.iter().take(extra).for_each(|name| Storage.delete(name));
        }
        crate::files::write(&name, self.text.as_bytes());
    }
}
