//! Other tools for presets save the letters with accents as two or more wrong ones. Here they get them back.

const LONGEST: usize = 4;

fn single_byte(ch: char) -> Option<u8> {
    if let Ok(byte) = u8::try_from(ch) {
        return Some(byte);
    }
    // Windows-1252 printable characters mapped from 0x80..=0x9F when UTF-8 was decoded as CP1252.
    Some(match ch {
        '\u{20AC}' => 0x80,
        '\u{201A}' => 0x82,
        '\u{0192}' => 0x83,
        '\u{201E}' => 0x84,
        '\u{2026}' => 0x85,
        '\u{2020}' => 0x86,
        '\u{2021}' => 0x87,
        '\u{02C6}' => 0x88,
        '\u{2030}' => 0x89,
        '\u{0160}' => 0x8A,
        '\u{2039}' => 0x8B,
        '\u{0152}' => 0x8C,
        '\u{017D}' => 0x8E,
        '\u{2018}' => 0x91,
        '\u{2019}' => 0x92,
        '\u{201C}' => 0x93,
        '\u{201D}' => 0x94,
        '\u{2022}' => 0x95,
        '\u{2013}' => 0x96,
        '\u{2014}' => 0x97,
        '\u{02DC}' => 0x98,
        '\u{2122}' => 0x99,
        '\u{0161}' => 0x9A,
        '\u{203A}' => 0x9B,
        '\u{0153}' => 0x9C,
        '\u{017E}' => 0x9E,
        '\u{0178}' => 0x9F,
        _ => return None,
    })
}

fn letter(garbled: &[char]) -> Option<(char, usize)> {
    let mut bytes = [0; LONGEST];
    (2..=LONGEST.min(garbled.len())).find_map(|length| {
        for (byte, letter) in bytes.iter_mut().zip(&garbled[..length]) {
            *byte = single_byte(*letter)?;
        }
        let mut letters = str::from_utf8(&bytes[..length]).ok()?.chars();
        letters.next().filter(|letter| !letter.is_ascii() && letters.next().is_none()).map(|letter| (letter, length))
    })
}

pub fn repaired(text: &str) -> String {
    let letters: Vec<char> = text.chars().collect();
    let mut repaired = String::with_capacity(text.len());
    let mut rest = letters.as_slice();
    while let Some(&first) = rest.first() {
        let (letter, length) = letter(rest).unwrap_or((first, 1));
        repaired.push(letter);
        rest = &rest[length..];
    }
    repaired
}

pub fn repair(text: &mut String) {
    if !text.is_ascii() {
        *text = repaired(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn garbled(text: &str) -> String {
        text.bytes().map(char::from).collect()
    }

    #[test]
    fn texts_garbled_by_other_tools_get_their_letters_back() {
        for text in ["¡Sube!", "la posición está añadida", "ÁÉÍÓÚÑÜ àèìòù çãõ äöß ğış", "† ‡ – — ═ »", "plain", ""]
        {
            assert_eq!(repaired(&garbled(text)), text);
        }
        // Texts of labels and wired that were read as Latin-1 or Windows-1252.
        assert_eq!(
            repaired("Â¥ CafÃ© crÃ¨me Â¥\rgarÃ§on, menu Ã\u{00A0} midi"),
            "¥ Café crème ¥\rgarçon, menu à midi"
        );
        assert_eq!(repaired("CAFÃ‰ Ã€ â€™"), "CAFÉ À ’");
    }

    #[test]
    fn good_texts_stay_and_only_the_garbled_part_changes() {
        for text in ["¡Sube!", "la posición", "Ã", "Â", "ÑÑ ÓÓ", "1 → 2", "🙂 é"] {
            assert_eq!(repaired(text), text);
        }
        assert_eq!(repaired(&format!("posición → {}", garbled("lámpara"))), "posición → lámpara");
    }
}
