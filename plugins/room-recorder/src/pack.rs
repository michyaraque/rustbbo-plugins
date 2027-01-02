const BITS: u32 = 12;
const FARTHEST: usize = 65_535;
const SHORTEST: usize = 4;
const MOST: usize = 15;
const PATIENCE: usize = 6;

fn word(raw: &[u8], at: usize) -> Option<u32> {
    raw.get(at..at + SHORTEST)?.try_into().ok().map(u32::from_le_bytes)
}

fn put_length(out: &mut Vec<u8>, length: usize) {
    let mut left = length;
    while left >= 255 {
        out.push(255);
        left -= 255;
    }
    out.push(left as u8);
}

fn put(out: &mut Vec<u8>, plain: &[u8], copy: Option<(usize, usize)>) {
    let longer = copy.map_or(0, |(_, length)| length - SHORTEST);
    out.push((plain.len().min(MOST) << 4 | longer.min(MOST)) as u8);
    if plain.len() >= MOST {
        put_length(out, plain.len() - MOST);
    }
    out.extend_from_slice(plain);
    if let Some((back, _)) = copy {
        out.extend_from_slice(&(back as u16).to_le_bytes());
        if longer >= MOST {
            put_length(out, longer - MOST);
        }
    }
}

pub fn pack(raw: &[u8]) -> Vec<u8> {
    let mut seen = vec![0u32; 1 << BITS];
    let mut out = Vec::with_capacity(raw.len() / 3 + 16);
    let (mut at, mut told) = (0, 0);
    while let Some(here) = word(raw, at) {
        let slot = (here.wrapping_mul(0x9E37_79B1) >> (32 - BITS)) as usize;
        let before = std::mem::replace(&mut seen[slot], at as u32 + 1) as usize;
        let is_same = before > 0 && at + 1 - before <= FARTHEST && word(raw, before - 1) == Some(here);
        if !is_same {
            at += 1 + ((at - told) >> PATIENCE);
            continue;
        }
        let from = before - 1;
        let more = raw[at + SHORTEST..].iter().zip(&raw[from + SHORTEST..]).take_while(|(a, b)| a == b).count();
        put(&mut out, &raw[told..at], Some((at - from, SHORTEST + more)));
        at += SHORTEST + more;
        told = at;
    }
    put(&mut out, &raw[told..], None);
    out
}

struct Packed<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Packed<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let some = self.bytes.get(self.at..self.at.checked_add(length)?)?;
        self.at += length;
        Some(some)
    }

    fn length(&mut self, short: usize) -> Option<usize> {
        let mut length = short;
        if short == MOST {
            loop {
                let more = self.take(1)?[0];
                length += usize::from(more);
                if more < 255 {
                    break;
                }
            }
        }
        Some(length)
    }
}

pub fn unpack(packed: &[u8], length: usize) -> Option<Vec<u8>> {
    let mut packed = Packed { bytes: packed, at: 0 };
    let mut raw = Vec::with_capacity(length);
    while packed.at < packed.bytes.len() {
        let token = usize::from(packed.take(1)?[0]);
        let plain = packed.length(token >> 4)?;
        raw.extend_from_slice(packed.take(plain)?);
        if packed.at == packed.bytes.len() {
            break;
        }
        let back = usize::from(u16::from_le_bytes(packed.take(2)?.try_into().ok()?));
        let mut left = packed.length(token & MOST)? + SHORTEST;
        let from = raw.len().checked_sub(back).filter(|_| back > 0)?;
        if raw.len() + left > length {
            return None;
        }
        while left > 0 {
            let some = left.min(raw.len() - from);
            raw.extend_from_within(from..from + some);
            left -= some;
        }
    }
    (raw.len() == length).then_some(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_comes_back_the_same() {
        let mut seed = 7u32;
        let mut random = move || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed >> 16
        };
        for length in [0usize, 1, 3, 4, 5, 15, 16, 300, 5_000, 200_000] {
            let noise: Vec<u8> = (0..length).map(|_| random() as u8).collect();
            let lines: Vec<u8> = (0..length).map(|at| if at % 97 < 90 { (at % 90) as u8 } else { random() as u8 }).collect();
            for raw in [noise, lines, vec![9; length]] {
                let packed = pack(&raw);
                assert_eq!(unpack(&packed, raw.len()).as_ref(), Some(&raw), "{length}");
                assert!(packed.len() <= raw.len() + raw.len() / 200 + 16);
            }
        }
    }

    #[test]
    fn what_is_broken_is_refused() {
        let raw: Vec<u8> = (0..4_000).map(|at| (at % 50) as u8).collect();
        let packed = pack(&raw);
        assert!(packed.len() < 300);
        assert_eq!(unpack(&packed, raw.len() + 1), None);
        assert_eq!(unpack(&packed[..packed.len() / 2], raw.len()), None);
        for at in 0..packed.len() {
            let mut hurt = packed.clone();
            hurt[at] ^= 0x5A;
            let _ = unpack(&hurt, raw.len());
        }
    }
}
