//! The settings of the wired as the hotel sends them and as it wants them back,
//! including their categories, the allowed `InputSources` inspection, and validation error decoding.

use plugins::packets::Fields;
use plugins::prelude::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WiredKind {
    Trigger,
    Condition,
    Action,
    Addon,
    Selector,
    Variable,
}

impl WiredKind {
    pub const ALL: [Self; 6] = [Self::Trigger, Self::Condition, Self::Action, Self::Addon, Self::Selector, Self::Variable];

    pub fn of(class: &str) -> Option<Self> {
        const PREFIXES: [(&str, WiredKind); 11] = [
            ("wf_trg_", WiredKind::Trigger),
            ("wf_cnd_", WiredKind::Condition),
            ("test_cnd_", WiredKind::Condition),
            ("wf_act_", WiredKind::Action),
            ("wf_xtra_", WiredKind::Addon),
            ("wf_slc_", WiredKind::Selector),
            ("wf_var_", WiredKind::Variable),
            ("wf_proto_trg_", WiredKind::Trigger),
            ("wf_proto_cnd_", WiredKind::Condition),
            ("wf_ltdproto_act_", WiredKind::Action),
            ("test_act_", WiredKind::Action),
        ];
        if let Some((_, kind)) = PREFIXES.iter().find(|(prefix, _)| class.starts_with(prefix)) {
            return Some(*kind);
        }
        if Self::is_old(class) {
            if class.contains("_trg_") {
                return Some(WiredKind::Trigger);
            }
            if class.contains("_cnd_") {
                return Some(WiredKind::Condition);
            }
            if class.contains("_act_") {
                return Some(WiredKind::Action);
            }
            if class.contains("_xtra_") {
                return Some(WiredKind::Addon);
            }
            if class.contains("_slc_") {
                return Some(WiredKind::Selector);
            }
            if class.contains("_var_") {
                return Some(WiredKind::Variable);
            }
        }
        None
    }

    /// Whether it is one of the first wired, which are rare. The hotel may not show their settings.
    pub fn is_old(class: &str) -> bool {
        ["wf_proto_", "wf_ltdproto_", "test_"].iter().any(|prefix| class.starts_with(prefix))
    }

    pub fn shown_by(name: Incoming) -> Option<Self> {
        Some(match name {
            Incoming::WiredFurniTrigger => Self::Trigger,
            Incoming::WiredFurniCondition => Self::Condition,
            Incoming::WiredFurniAction => Self::Action,
            Incoming::WiredFurniAddon => Self::Addon,
            Incoming::WiredFurniSelector => Self::Selector,
            Incoming::WiredFurniVariable => Self::Variable,
            _ => return None,
        })
    }
}

/// What only one kind of wired has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Extra {
    #[default]
    None,
    Delay(i32),
    Quantifier(i32),
    Selector {
        filter: bool,
        inverse: bool,
    },
}

/// Allowed furni and user source slots reported by the hotel inside `WiredFurni*`.
/// Used to auto-recover from `invalid_furni_source_count` / `invalid_user_source_count`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputSources {
    pub allowed_furni: Vec<Vec<i32>>,
    pub allowed_users: Vec<Vec<i32>>,
    pub default_furni: Vec<i32>,
    pub default_users: Vec<i32>,
}

impl InputSources {
    fn read(fields: &mut Fields) -> Option<Self> {
        let allowed_furni = read_nested_ints(fields)?;
        let allowed_users = read_nested_ints(fields)?;
        let default_furni = fields.take::<Vec<i32>>()?;
        let default_users = fields.take::<Vec<i32>>()?;
        Some(Self { allowed_furni, allowed_users, default_furni, default_users })
    }

    /// Adapts saved `furni_sources` and `user_sources` to match the exact slot counts and allowed
    /// values accepted by this wired box on the target hotel.
    pub fn clamp(&self, furni_sources: &[i32], user_sources: &[i32]) -> (Vec<i32>, Vec<i32>) {
        let furni = clamp_slots(furni_sources, &self.allowed_furni, &self.default_furni);
        let users = clamp_slots(user_sources, &self.allowed_users, &self.default_users);
        (furni, users)
    }
}

fn read_nested_ints(fields: &mut Fields) -> Option<Vec<Vec<i32>>> {
    let count = fields.take::<i32>()?.max(0) as usize;
    let mut out = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        out.push(fields.take::<Vec<i32>>()?);
    }
    Some(out)
}

fn clamp_slots(given: &[i32], allowed: &[Vec<i32>], defaults: &[i32]) -> Vec<i32> {
    if allowed.is_empty() && defaults.is_empty() {
        return Vec::new();
    }
    let count = allowed.len().max(defaults.len());
    let mut out = Vec::with_capacity(count);
    for index in 0..count {
        let allowed_slot = allowed.get(index);
        let chosen = given
            .get(index)
            .copied()
            .filter(|val| allowed_slot.is_none_or(|list| list.is_empty() || list.contains(val)))
            .or_else(|| defaults.get(index).copied())
            .or_else(|| allowed_slot.and_then(|list| list.first().copied()))
            .unwrap_or(0);
        out.push(chosen);
    }
    out
}

/// The settings of a wired, with the numbers of the furni of the room.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WiredSettings {
    pub id: i32,
    pub options: Vec<i32>,
    pub config: String,
    pub items: Vec<i32>,
    pub second_items: Vec<i32>,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub extra: Extra,
    pub input_sources: Option<InputSources>,
}

impl WiredSettings {
    /// Reads the settings and (when present) the allowed `InputSources` of a `WiredFurni*` packet.
    pub fn read(kind: WiredKind, mut fields: Fields) -> Option<Self> {
        let (_most, items, second_items) = fields.take::<(i32, Vec<i32>, Vec<i32>)>()?;
        let (_type, id, config) = fields.take::<(i32, i32, String)>()?;
        let (options, variable_ids) = fields.take::<(Vec<i32>, Vec<String>)>()?;
        let (furni_sources, user_sources, _code) = fields.take::<(Vec<i32>, Vec<i32>, i32)>()?;
        let extra = match kind {
            WiredKind::Action => Extra::Delay(fields.take()?),
            WiredKind::Condition => Extra::Quantifier(fields.take()?),
            WiredKind::Selector => Extra::Selector { filter: fields.take()?, inverse: fields.take()? },
            WiredKind::Trigger | WiredKind::Addon | WiredKind::Variable => Extra::None,
        };
        let input_sources = fields.take::<bool>().and_then(|_| InputSources::read(&mut fields));
        Some(Self { id, options, config, items, second_items, furni_sources, user_sources, variable_ids, extra, input_sources })
    }

    pub fn save(&self, kind: WiredKind) {
        let message = match kind {
            WiredKind::Trigger => Outgoing::UpdateTrigger,
            WiredKind::Condition => Outgoing::UpdateCondition,
            WiredKind::Action => Outgoing::UpdateAction,
            WiredKind::Addon => Outgoing::UpdateAddon,
            WiredKind::Selector => Outgoing::UpdateSelector,
            WiredKind::Variable => Outgoing::UpdateVariable,
        };
        let head = (self.id, &self.options, &self.config, &self.items);
        let tail = (&self.furni_sources, &self.user_sources, &self.variable_ids, &self.second_items);
        match self.extra {
            Extra::None => message.send((head, tail)),
            Extra::Delay(number) | Extra::Quantifier(number) => message.send((head, number, tail)),
            Extra::Selector { filter, inverse } => message.send((head, filter, inverse, tail)),
        }
    }
}

/// Structured `WiredValidationError` payload decoded from the hotel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub key: String,
    pub detail: String,
}

impl ValidationError {
    pub fn read(packet: &PacketIn) -> Self {
        let (key, params) = packet
            .read::<(String, Vec<(String, String)>)>()
            .unwrap_or_else(|| (packet.read::<String>().unwrap_or_default(), Vec::new()));
        let trimmed = key.trim().to_owned();
        let detail = Hotel
            .text(&trimmed)
            .filter(|text| !text.trim().is_empty() && text.trim() != trimmed)
            .map(|text| fill_params(&text, &params))
            .unwrap_or_else(|| trimmed.clone());
        Self { key: trimmed, detail }
    }

    pub fn short_key(&self) -> &str {
        self.key.strip_prefix("wiredfurni.error.").unwrap_or(&self.key)
    }

    pub fn is_source_count(&self) -> bool {
        let short = self.short_key();
        short.contains("source_count")
    }

    /// Whether it needs the chests, which are set up last.
    pub fn is_chest_error(&self) -> bool {
        let short = self.short_key();
        short.contains("chest") || short.contains("contract")
    }
}

fn fill_params(template: &str, params: &[(String, String)]) -> String {
    let mut rest = template;
    let mut out = String::new();
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        if let Some((name, tail)) = after.split_once('%')
            && !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && let Some((_, value)) = params.iter().find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            out.push_str(value);
            rest = tail;
        } else {
            out.push('%');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// A variable of the wired of the room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: String,
    pub name: String,
    pub is_custom: bool,
    pub target: i32,
    pub has_value: bool,
}

const CUSTOM: i32 = 0;

fn read_variable(fields: &mut Fields) -> Option<Named> {
    let _hash = fields.take::<i32>()?;
    let (id, kind, name) = fields.take::<(String, i32, String)>()?;
    let (_availability, target) = fields.take::<(i32, i32)>()?;
    let ((_, _, has_value, _), (_, _, _, _), _) = fields.take::<((bool, bool, bool, bool), (bool, bool, bool, bool), bool)>()?;
    if fields.take::<bool>()? {
        let _texts = fields.take::<Vec<(i32, String)>>()?;
        if fields.take::<bool>()? {
            let _other = fields.take::<String>()?;
        }
    }
    Some(Named { id, name, is_custom: kind == CUSTOM, target, has_value })
}

/// The variables of a message, and whether no more are coming.
pub fn read_variables(mut fields: Fields) -> Option<(Vec<Named>, bool)> {
    let (_hash, is_last, _gone) = fields.take::<(i32, bool, Vec<String>)>()?;
    let count = fields.take::<i32>()?;
    let all = (0..count).map(|_| read_variable(&mut fields)).collect::<Option<_>>()?;
    Some((all, is_last))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wired_categories_include_older_prefixes() {
        assert_eq!(WiredKind::of("test_cnd_not_in_group"), Some(WiredKind::Condition));
        assert_eq!(WiredKind::of("wf_slc_users_group"), Some(WiredKind::Selector));
        assert_eq!(WiredKind::of("wf_var_furni"), Some(WiredKind::Variable));
        assert!(WiredKind::is_old("wf_proto_trg_test") && WiredKind::is_old("test_cnd_not_in_group"));
    }

    #[test]
    fn input_sources_clamp_invalid_source_counts() {
        let sources = InputSources {
            allowed_furni: vec![vec![0, 100, 200]],
            allowed_users: vec![vec![0, 200], vec![0, 201]],
            default_furni: vec![100],
            default_users: vec![0, 201],
        };
        assert_eq!(sources.clamp(&[999, 100], &[200]), (vec![100], vec![200, 201]));
        assert_eq!(sources.clamp(&[200, 100, 0], &[]), (vec![200], vec![0, 201]));
    }
}
