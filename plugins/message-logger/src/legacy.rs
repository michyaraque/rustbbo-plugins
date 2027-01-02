use plugins::prelude::*;

use crate::entry::{Entry, Kind};

struct Scanner<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Self { bytes: text.as_bytes(), at: 0 }
    }

    fn peek(&mut self) -> Option<u8> {
        while self.bytes.get(self.at).is_some_and(u8::is_ascii_whitespace) {
            self.at += 1;
        }
        self.bytes.get(self.at).copied()
    }

    fn eat(&mut self, wanted: u8) -> bool {
        let is_there = self.peek() == Some(wanted);
        self.at += usize::from(is_there);
        is_there
    }

    fn text(&mut self) -> Option<String> {
        if !self.eat(b'"') {
            return None;
        }
        let mut out: Vec<u8> = Vec::new();
        loop {
            let run = self.bytes.get(self.at..)?.iter().position(|byte| matches!(byte, b'"' | b'\\'))?;
            out.extend_from_slice(&self.bytes[self.at..self.at + run]);
            self.at += run;
            let is_end = self.bytes[self.at] == b'"';
            self.at += 1;
            if is_end {
                return String::from_utf8(out).ok();
            }
            let escaped = *self.bytes.get(self.at)?;
            self.at += 1;
            match escaped {
                b'n' => out.push(b'\n'),
                b't' => out.push(b'\t'),
                b'r' => out.push(b'\r'),
                b'b' => out.push(0x08),
                b'f' => out.push(0x0c),
                b'u' => {
                    let letter = self.unicode()?;
                    out.extend_from_slice(letter.encode_utf8(&mut [0; 4]).as_bytes());
                }
                other => out.push(other),
            }
        }
    }

    fn hex(&mut self) -> Option<u32> {
        let digits = std::str::from_utf8(self.bytes.get(self.at..self.at + 4)?).ok()?;
        self.at += 4;
        u32::from_str_radix(digits, 16).ok()
    }

    fn unicode(&mut self) -> Option<char> {
        let first = self.hex()?;
        if (0xD800..0xDC00).contains(&first) && self.bytes.get(self.at..self.at + 2) == Some(b"\\u") {
            self.at += 2;
            let second = self.hex()?;
            return char::from_u32(0x10000 + ((first - 0xD800) << 10) + (second.wrapping_sub(0xDC00) & 0x3FF));
        }
        char::from_u32(first).or(Some(char::REPLACEMENT_CHARACTER))
    }

    fn number(&mut self) -> Option<i64> {
        self.peek()?;
        let start = self.at;
        while self.bytes.get(self.at).is_some_and(|byte| byte.is_ascii_digit() || matches!(byte, b'-' | b'+' | b'.' | b'e' | b'E')) {
            self.at += 1;
        }
        let written = std::str::from_utf8(&self.bytes[start..self.at]).ok()?;
        written.parse::<i64>().ok().or_else(|| written.parse::<f64>().ok().map(|number| number as i64))
    }

    fn word(&mut self) -> Option<bool> {
        for (word, value) in [(&b"true"[..], Some(true)), (b"false", Some(false)), (b"null", None)] {
            if self.bytes.get(self.at..self.at + word.len()) == Some(word) {
                self.at += word.len();
                return value;
            }
        }
        None
    }

    fn skip(&mut self) -> Option<()> {
        match self.peek()? {
            b'"' => self.text().map(drop),
            b'{' => self.object(|scanner, _| scanner.skip()),
            b'[' => self.list(|scanner| scanner.skip()),
            b't' | b'f' | b'n' => {
                self.word();
                Some(())
            }
            _ => self.number().map(drop),
        }
    }

    fn object(&mut self, mut field: impl FnMut(&mut Self, &str) -> Option<()>) -> Option<()> {
        if !self.eat(b'{') {
            return None;
        }
        if self.eat(b'}') {
            return Some(());
        }
        loop {
            let name = self.text()?;
            if !self.eat(b':') {
                return None;
            }
            field(self, &name)?;
            if self.eat(b'}') {
                return Some(());
            }
            if !self.eat(b',') {
                return None;
            }
        }
    }

    fn list(&mut self, mut item: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        if !self.eat(b'[') {
            return None;
        }
        if self.eat(b']') {
            return Some(());
        }
        loop {
            item(self)?;
            if self.eat(b']') {
                return Some(());
            }
            if !self.eat(b',') {
                return None;
            }
        }
    }
}

fn kind_named(name: &str) -> Kind {
    match name {
        "Shout" => Kind::Shout,
        "Whisper" => Kind::Whisper,
        "Bot" => Kind::Bot,
        "Pet" => Kind::Pet,
        "Arrived" => Kind::Arrived,
        "Left" => Kind::Left,
        "Test" => Kind::Test,
        _ => Kind::Say,
    }
}

fn look(scanner: &mut Scanner) -> Option<Look> {
    let (mut figure, mut gender) = (String::new(), Gender::Male);
    scanner.object(|scanner, name| {
        match name {
            "figure" => figure = scanner.text()?,
            "gender" => gender = if scanner.text()? == "Female" { Gender::Female } else { Gender::Male },
            _ => scanner.skip()?,
        }
        Some(())
    })?;
    Some(Look::new(&figure, gender))
}

fn entry(scanner: &mut Scanner) -> Option<Entry> {
    let mut entry = Entry::default();
    scanner.object(|scanner, name| {
        match name {
            "at" => entry.at = scanner.number()?,
            "kind" => entry.kind = kind_named(&scanner.text()?),
            "who" => entry.who = scanner.text()?,
            "to" => entry.to = scanner.text()?,
            "text" => entry.text = scanner.text()?,
            "room" => entry.room = scanner.text()?,
            "look" => entry.look = look(scanner)?,
            _ => scanner.skip()?,
        }
        Some(())
    })?;
    Some(entry)
}

pub fn entries(text: &str) -> Option<Vec<Entry>> {
    let mut scanner = Scanner::new(text);
    let mut entries = Vec::new();
    scanner.list(|scanner| {
        entries.push(entry(scanner)?);
        Some(())
    })?;
    Some(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_logs_of_version_1_2_are_read_letter_by_letter() {
        let written = r#"[{"at":1798768539,"kind":"Shout","look":{"figure":"hr-890-44.hd-600-1","gender":"Female"},"room":"Caf\u00e9 \ud83d\ude00","text":"a\"b\\c\nd","to":"","who":"ser5-i-30-1","extra":[1,{"x":null}]},
            {"at":5,"kind":"Arrived","look":{"figure":"","gender":"Male"},"room":"","text":"entered","to":"","who":"Ann"}]"#;
        let read = entries(written).unwrap_or_default();
        assert_eq!(read.len(), 2);
        assert_eq!((read[0].at, read[0].kind, read[0].look.gender), (1_798_768_539, Kind::Shout, Gender::Female));
        assert_eq!((read[0].room.as_str(), read[0].text.as_str()), ("Café 😀", "a\"b\\c\nd"));
        assert_eq!((read[1].who.as_str(), read[1].kind), ("Ann", Kind::Arrived));
    }

    #[test]
    fn a_broken_file_is_not_read() {
        assert_eq!(entries(r#"[{"at":1,"who":"Pip""#), None);
        assert_eq!(entries("nothing"), None);
    }
}
