use plugins::prelude::*;

use crate::entry::{Entry, Kind};
use crate::journal::Chunk;

const FIELD: char = '\t';
const ITEM: char = '\u{1f}';

fn escape(text: &str, out: &mut String) {
    let mut rest = text;
    while let Some(at) = rest.bytes().position(|byte| matches!(byte, b'\\' | b'\t' | b'\n' | b'\r' | 0x1f)) {
        out.push_str(&rest[..at]);
        out.push_str(match rest.as_bytes()[at] {
            b'\\' => "\\\\",
            b'\t' => "\\t",
            b'\n' => "\\n",
            b'\r' => "\\r",
            _ => "\\u",
        });
        rest = &rest[at + 1..];
    }
    out.push_str(rest);
}

fn unescape(text: &str) -> String {
    let Some((first, mut rest)) = text.split_once('\\') else { return text.to_owned() };
    let mut plain = String::with_capacity(text.len());
    plain.push_str(first);
    loop {
        let mut letters = rest.chars();
        match letters.next() {
            Some('t') => plain.push(FIELD),
            Some('n') => plain.push('\n'),
            Some('r') => plain.push('\r'),
            Some('u') => plain.push(ITEM),
            Some(other) => plain.push(other),
            None => {}
        }
        rest = letters.as_str();
        let Some((run, after)) = rest.split_once('\\') else { break };
        plain.push_str(run);
        rest = after;
    }
    plain.push_str(rest);
    plain
}

fn list(items: &[String], out: &mut String) {
    for (at, item) in items.iter().enumerate() {
        if at > 0 {
            out.push(ITEM);
        }
        escape(item, out);
    }
}

fn unlist(text: &str) -> Vec<String> {
    if text.is_empty() { Vec::new() } else { text.split(ITEM).map(unescape).collect() }
}

pub fn kind_code(kind: Kind) -> &'static str {
    match kind {
        Kind::Say => "say",
        Kind::Shout => "shout",
        Kind::Whisper => "whisper",
        Kind::Bot => "bot",
        Kind::Pet => "pet",
        Kind::Arrived => "arrived",
        Kind::Left => "left",
        Kind::Test => "test",
    }
}

fn kind_of(code: &str) -> Kind {
    match code.to_ascii_lowercase().as_str() {
        "shout" => Kind::Shout,
        "whisper" => Kind::Whisper,
        "bot" => Kind::Bot,
        "pet" => Kind::Pet,
        "arrived" => Kind::Arrived,
        "left" => Kind::Left,
        "test" => Kind::Test,
        _ => Kind::Say,
    }
}

fn gender_of(code: &str) -> Gender {
    if code.starts_with(['F', 'f']) { Gender::Female } else { Gender::Male }
}

pub fn write_entries(entries: &[Entry]) -> String {
    let mut out = String::with_capacity(entries.len() * 160);
    for entry in entries {
        out.push_str(&entry.at.to_string());
        for field in [kind_code(entry.kind), &entry.who, &entry.to, &entry.text, &entry.room, &entry.look.figure] {
            out.push(FIELD);
            escape(field, &mut out);
        }
        out.push(FIELD);
        out.push(if entry.look.gender == Gender::Female { 'F' } else { 'M' });
        out.push('\n');
    }
    out
}

pub fn read_entries(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split(FIELD).collect();
        let field = |at: usize| fields.get(at).copied().unwrap_or_default();
        let Ok(at) = field(0).parse() else { continue };
        let look = Look::new(&unescape(field(6)), gender_of(field(7)));
        entries.push(Entry {
            at,
            kind: kind_of(field(1)),
            who: unescape(field(2)),
            to: unescape(field(3)),
            text: unescape(field(4)),
            room: unescape(field(5)),
            look,
        });
    }
    entries
}

pub fn write_chunks(chunks: &[Chunk]) -> String {
    let mut out = String::with_capacity(chunks.len() * 200);
    for chunk in chunks {
        let numbers = [chunk.day, i64::from(chunk.part), i64::from(chunk.count), chunk.first_at, chunk.last_at, i64::from(chunk.bytes)];
        for number in numbers {
            out.push_str(&number.to_string());
            out.push(FIELD);
        }
        out.push(if chunk.is_unread { '1' } else { '0' });
        out.push(FIELD);
        list(&chunk.rooms, &mut out);
        out.push(FIELD);
        list(&chunk.people, &mut out);
        out.push('\n');
    }
    out
}

pub fn read_chunks(text: &str) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    for line in text.lines().filter(|line| !line.is_empty()) {
        let fields: Vec<&str> = line.split(FIELD).collect();
        let field = |at: usize| fields.get(at).copied().unwrap_or_default();
        let number = |at: usize| field(at).parse::<i64>().ok();
        let (Some(day), Some(part)) = (number(0), number(1)) else { continue };
        chunks.push(Chunk {
            day,
            part: part as u32,
            count: number(2).unwrap_or_default() as u32,
            first_at: number(3).unwrap_or_default(),
            last_at: number(4).unwrap_or_default(),
            bytes: number(5).unwrap_or_default() as u32,
            is_unread: field(6) == "1",
            rooms: unlist(field(7)),
            people: unlist(field(8)),
        });
    }
    chunks
}

pub fn read(name: &str) -> Option<String> {
    let bytes = Storage.read_bytes(name)?;
    Some(String::from_utf8(bytes).unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned()))
}

pub fn write(name: &str, text: &str) -> bool {
    Storage.write_bytes(name, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_come_back_as_they_were_written() {
        let look = Look::new("hd-180-1.ch-210-66", Gender::Female);
        let tricky = Entry::new(1_900_000_000, Kind::Whisper, "Pip\tPop", "line one\nline two \\ \u{1f} end")
            .to("Bob")
            .look(Some(look))
            .room("Café ★");
        let plain = Entry::new(5, Kind::Arrived, "Ann", "entered the room");
        let written = write_entries(&[tricky.clone(), plain.clone()]);
        assert_eq!(written.lines().count(), 2, "{written}");
        assert_eq!(read_entries(&written), [tricky, plain]);
    }

    #[test]
    fn the_index_comes_back_as_it_was_written() {
        let chunk = Chunk {
            day: 20_817,
            part: 6,
            count: 200,
            first_at: 1,
            last_at: 2,
            people: vec!["Pip".into(), ":Brett\t".into(), "a\u{1f}b".into()],
            rooms: vec!["Cafezinho".into()],
            bytes: 45_519,
            is_unread: true,
        };
        let empty = Chunk { day: 1, part: 0, ..Chunk::default() };
        assert_eq!(read_chunks(&write_chunks(&[chunk.clone(), empty.clone()])), [chunk, empty]);
    }

    #[test]
    fn a_broken_line_is_left_out() {
        assert_eq!(read_entries("not a number\tsay\n\n").len(), 0);
        assert_eq!(read_chunks("x\t1\n").len(), 0);
    }
}
