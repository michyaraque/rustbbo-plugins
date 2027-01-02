use plugins::prelude::*;

const BOXES: &[u8] = include_bytes!("../data/boxes.bin");
const ENTRY: usize = 16;
const KIND: usize = 1 + 8 * 8;
const EMPTY: i16 = i16::MAX;
const HALF: (i32, i32) = (32, 55);

type Box4 = [i32; 4];

fn word(at: usize) -> usize {
    BOXES.get(at..at + 4).and_then(|bytes| bytes.try_into().ok()).map_or(0, u32::from_le_bytes) as usize
}

fn garment(number: usize) -> Option<(usize, usize, usize)> {
    let (mut from, mut to) = (0, word(0));
    let boxes = 4 + to * ENTRY;
    while from < to {
        let middle = usize::midpoint(from, to);
        let at = 4 + middle * ENTRY;
        match word(at).cmp(&number) {
            std::cmp::Ordering::Equal => return Some((word(at + 4), boxes + word(at + 8), word(at + 12))),
            std::cmp::Ordering::Less => from = middle + 1,
            std::cmp::Ordering::Greater => to = middle,
        }
    }
    None
}

fn box_at(at: usize) -> Option<Box4> {
    let side = |side: usize| Some(i16::from_le_bytes(BOXES.get(at + side * 2..at + side * 2 + 2)?.try_into().ok()?));
    let sides = [side(0)?, side(1)?, side(2)?, side(3)?];
    (sides[0] != EMPTY).then(|| sides.map(i32::from))
}

fn bounds(look: &Look, facing: usize) -> Option<Box4> {
    let numbers = look.figure.split('.').filter_map(|part| part.split('-').nth(1)?.parse().ok());
    room_of(&numbers.filter_map(garment).collect::<Vec<_>>(), facing)
}

fn room_of(garments: &[(usize, usize, usize)], facing: usize) -> Option<Box4> {
    let hidden = garments.iter().fold(0, |all, (hides, ..)| all | hides);
    let kinds = garments.iter().flat_map(|(_, start, count)| (0..*count).map(move |kind| start + kind * KIND));
    let seen = kinds.filter(|at| hidden >> BOXES[*at] & 1 == 0).filter_map(|at| box_at(at + 1 + facing * 8));
    seen.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])])
}

pub fn middle(look: &Look, facing: usize, feet: (i32, i32)) -> (i32, i32) {
    let Some([left, top, right, bottom]) = bounds(look, facing % 8) else { return (feet.0, feet.1 - 44) };
    let moved = |half: i32, from: i32, to: i32| (2 * half - (to - from)).div_euclid(2) - from;
    (feet.0 + HALF.0 - moved(HALF.0, left, right), feet.1 + HALF.1 - moved(HALF.1, top, bottom))
}

const SIDES: [Direction; 6] = [Direction::East, Direction::West, Direction::North, Direction::South, Direction::SouthEast, Direction::NorthEast];

pub fn side_of(alone: &Look) -> Direction {
    SIDES.into_iter().find(|side| bounds(alone, *side as usize).is_some()).unwrap_or(Direction::East)
}

pub fn size_of(number: u32) -> (i32, i32) {
    let Some(garment) = garment(number as usize) else { return (0, 0) };
    let room = SIDES.into_iter().find_map(|side| room_of(&[garment], side as usize));
    room.map_or((0, 0), |[left, top, right, bottom]| (right - left, bottom - top))
}
