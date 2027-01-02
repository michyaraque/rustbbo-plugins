use std::collections::BTreeMap;

static DATA: &str = include_str!("furni_index.tsv");
static OFFSETS: &[(&str, u32)] = include!("furni_index_offsets.rs");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub code: &'static str,
    pub desc: &'static str,
    pub colors: &'static str,
    pub tags: &'static str,
    pub size: &'static str,
    pub rotations: &'static str,
    pub variants: &'static str,
}

fn parse(line: &'static str) -> Entry {
    let mut parts = line.split('\t');
    let code = parts.next().unwrap_or_default();
    let desc = parts.next().unwrap_or_default();
    let colors = parts.next().unwrap_or_default();
    let tags = parts.next().unwrap_or_default();
    let size = parts.next().unwrap_or_default();
    let rotations = parts.next().unwrap_or_default();
    let variants = parts.next().unwrap_or_default();
    Entry { code, desc, colors, tags, size, rotations, variants }
}

fn listed(csv: &str) -> String {
    csv.split(',').filter(|item| !item.is_empty()).collect::<Vec<_>>().join(", ")
}

fn variant_label(key: &str) -> String {
    let (word, rest) = if let Some(rest) = key.strip_prefix('s') {
        ("state", rest)
    } else if let Some(rest) = key.strip_prefix('r') {
        ("rotation", rest)
    } else {
        return key.to_owned();
    };
    if !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit()) { format!("{word} {rest}") } else { key.to_owned() }
}

impl Entry {
    pub fn brief(&self) -> String {
        if self.tags.is_empty() { self.desc.to_owned() } else { format!("{} | tags: {}", self.desc, listed(self.tags)) }
    }

    pub fn detail(&self) -> String {
        let mut parts = vec![self.desc.to_owned()];
        if !self.colors.is_empty() {
            parts.push(format!("colors: {}", listed(self.colors)));
        }
        if !self.tags.is_empty() {
            parts.push(format!("tags: {}", listed(self.tags)));
        }
        if !self.size.is_empty() {
            parts.push(format!("size: {}", self.size));
        }
        if !self.rotations.is_empty() {
            parts.push(format!("rotations: {}", listed(self.rotations)));
        }
        if !self.variants.is_empty() {
            let variants: Vec<String> = self
                .variants
                .split('|')
                .filter_map(|item| {
                    let (key, desc) = item.split_once('=')?;
                    Some(format!("{}: {desc}", variant_label(key)))
                })
                .collect();
            if !variants.is_empty() {
                parts.push(format!("states and rotations: {}", variants.join("; ")));
            }
        }
        parts.join(" | ")
    }
}

fn line_of(index: usize) -> Option<&'static str> {
    let start = OFFSETS.get(index)?.1 as usize;
    let end = OFFSETS.get(index + 1).map_or(DATA.len(), |(_, offset)| *offset as usize);
    DATA.get(start..end).map(|line| line.trim_end_matches('\n'))
}

pub fn find(code: &str) -> Option<Entry> {
    let code = code.trim();
    if code.is_empty() {
        return None;
    }
    let index = OFFSETS.binary_search_by_key(&code, |(name, _)| *name).ok()?;
    line_of(index).map(parse)
}

pub fn notes<'a>(codes: impl IntoIterator<Item = &'a str>) -> BTreeMap<&'a str, String> {
    let mut found = BTreeMap::new();
    for code in codes {
        let wanted = code.trim();
        if wanted.is_empty() || found.contains_key(wanted) {
            continue;
        }
        if let Some(entry) = find(wanted) {
            found.insert(wanted, entry.brief());
        }
    }
    found
}
