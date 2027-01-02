//! How wide a text is drawn. A canvas does not say it, and a name that is too long has to be cut.

/// The first letter of the tables.
const FIRST: u32 = 32;
/// In thousandths of the size of the letters.
const PLAIN: [u16; 352] = [
    235, 280, 422, 671, 568, 862, 670, 245, 328, 328, 484, 568, 250, 303, 250, 388, 568, 568, 568, 568, 568, 568, 568, 568, 568, 568, 250,
    250, 568, 568, 568, 408, 954, 667, 647, 624, 717, 575, 541, 676, 709, 273, 504, 633, 523, 875, 732, 782, 612, 782, 633, 536, 569, 692,
    660, 933, 635, 602, 577, 333, 388, 333, 568, 496, 380, 526, 593, 469, 593, 563, 390, 582, 575, 257, 257, 526, 277, 865, 578, 594, 593,
    593, 390, 450, 406, 578, 506, 781, 515, 501, 475, 337, 842, 337, 568, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 235, 280, 568, 568, 568, 1057, 283, 496, 380, 818, 1065, 503, 0, 303, 818, 380, 336, 506, 363, 363,
    380, 1110, 1179, 250, 380, 363, 644, 784, 878, 878, 878, 408, 667, 667, 667, 667, 667, 667, 939, 624, 575, 575, 575, 575, 273, 273,
    273, 273, 730, 732, 782, 782, 782, 782, 782, 568, 782, 692, 692, 692, 692, 602, 613, 627, 526, 526, 526, 526, 526, 526, 863, 469, 563,
    563, 563, 563, 257, 257, 257, 257, 593, 578, 594, 594, 594, 594, 594, 938, 594, 578, 578, 578, 578, 501, 593, 501, 667, 526, 667, 526,
    667, 526, 624, 469, 624, 469, 624, 469, 624, 469, 717, 626, 730, 593, 575, 563, 575, 563, 575, 563, 575, 563, 575, 563, 676, 582, 676,
    582, 676, 582, 676, 582, 709, 575, 735, 575, 273, 257, 273, 257, 273, 257, 273, 257, 273, 257, 772, 514, 504, 257, 633, 526, 541, 523,
    277, 523, 277, 523, 288, 523, 373, 541, 291, 732, 578, 732, 578, 732, 578, 578, 732, 578, 782, 594, 782, 594, 782, 594, 997, 951, 633,
    390, 633, 390, 633, 390, 536, 450, 536, 450, 536, 450, 536, 450, 569, 406, 569, 406, 569, 406, 692, 578, 692, 578, 692, 578, 692, 578,
    692, 578, 692, 578, 933, 781, 602, 501, 602, 577, 475, 577, 475, 577, 475, 277,
];
/// In thousandths of the size of the letters.
const BOLD: [u16; 352] = [
    240, 286, 465, 699, 568, 918, 705, 247, 356, 356, 502, 568, 246, 340, 246, 437, 568, 568, 568, 568, 568, 568, 568, 568, 568, 568, 246,
    246, 568, 568, 568, 455, 974, 721, 672, 648, 737, 606, 574, 702, 734, 316, 529, 684, 563, 897, 756, 790, 644, 790, 667, 582, 614, 707,
    722, 948, 675, 661, 610, 371, 437, 371, 568, 500, 286, 553, 604, 500, 604, 584, 422, 594, 589, 289, 289, 579, 316, 862, 589, 607, 604,
    604, 422, 485, 444, 589, 550, 784, 554, 547, 500, 371, 885, 371, 568, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 240, 286, 568, 568, 568, 1108, 302, 515, 536, 796, 1103, 597, 0, 340, 796, 376, 363, 590, 363, 363,
    286, 1179, 1199, 246, 326, 363, 752, 821, 878, 878, 878, 455, 721, 721, 721, 721, 721, 721, 994, 648, 606, 606, 606, 606, 316, 316,
    316, 316, 748, 756, 790, 790, 790, 790, 790, 568, 790, 707, 707, 707, 707, 661, 644, 659, 553, 553, 553, 553, 553, 553, 874, 500, 584,
    584, 584, 584, 289, 289, 289, 289, 601, 589, 607, 607, 607, 607, 607, 1001, 607, 589, 589, 589, 589, 547, 604, 547, 721, 553, 721, 553,
    721, 553, 648, 500, 648, 500, 648, 500, 648, 500, 737, 685, 748, 606, 606, 584, 606, 584, 606, 584, 606, 584, 606, 584, 702, 594, 702,
    594, 702, 594, 702, 594, 734, 589, 756, 599, 316, 289, 316, 289, 316, 289, 316, 289, 316, 289, 841, 576, 529, 289, 684, 579, 582, 563,
    316, 563, 316, 563, 370, 563, 518, 594, 364, 756, 589, 756, 589, 756, 589, 619, 756, 589, 790, 607, 790, 607, 790, 607, 997, 937, 667,
    422, 667, 422, 667, 422, 582, 485, 582, 485, 582, 485, 582, 485, 614, 444, 614, 444, 614, 444, 707, 589, 707, 589, 707, 589, 707, 589,
    707, 589, 707, 589, 948, 784, 661, 547, 661, 610, 500, 610, 500, 610, 500, 329,
];
/// What is not in the tables is as wide as this.
const USUAL: u16 = 568;
const REST: &str = "...";

fn letter(letter: char, is_bold: bool) -> u32 {
    let table = if is_bold { &BOLD } else { &PLAIN };
    let known = (letter as u32).checked_sub(FIRST).and_then(|at| table.get(at as usize));
    known.copied().filter(|width| *width > 0).unwrap_or(USUAL).into()
}

/// In pixels.
pub fn width(text: &str, size: u32, is_bold: bool) -> i32 {
    let all: u32 = text.chars().map(|one| letter(one, is_bold)).sum();
    (all * size).div_ceil(1_000) as i32
}

/// The text, or its beginning and three dots when it is wider than this.
pub fn cut(text: &str, room: i32, size: u32, is_bold: bool) -> String {
    if width(text, size, is_bold) <= room {
        return text.to_owned();
    }
    let room = (room - width(REST, size, is_bold)).max(0) as u32 * 1_000;
    let mut used = 0;
    let kept = text.chars().take_while(|one| {
        used += letter(*one, is_bold) * size;
        used <= room
    });
    kept.collect::<String>().trim_end().to_owned() + REST
}

/// The text in lines that are not wider than this.
pub fn wrap(text: &str, room: i32, size: u32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_inclusive([' ', '/']) {
        let Some(line) = lines.last_mut() else { break };
        if line.is_empty() || width(line, size, false) + width(word.trim_end(), size, false) <= room {
            line.push_str(word);
        } else {
            lines.push(word.to_owned());
        }
    }
    lines.into_iter().map(|line| cut(line.trim_end(), room, size, false)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_text_ends_in_dots_and_fits() {
        assert_eq!(cut("Small", 200, 12, false), "Small");
        let long = "The largest maze of the whole hotel with its wired";
        let short = cut(long, 120, 12, false);
        assert!(short.ends_with("...") && width(&short, 12, false) <= 120 && short.len() > 14, "{short}");
        assert!(width(long, 12, true) > width(long, 12, false) && cut("a", 0, 12, false) == "...");
    }

    #[test]
    fn a_text_is_told_in_several_lines() {
        let text = "Games/Mazes/The largest maze of the whole hotel";
        let lines = wrap(text, 100, 11);
        assert!(lines.len() > 1 && lines.iter().all(|line| width(line, 11, false) <= 100), "{lines:?}");
        assert_eq!(lines.concat().replace(' ', ""), text.replace(' ', ""));
    }
}
