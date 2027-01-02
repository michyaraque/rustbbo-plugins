use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::plan::Piece;

const MOST_BOXES: usize = 120;
const MOST_ITEMS: usize = 20;
const NO_VARIABLE: &str = "n";
const FURNI_SOURCES: [i32; 8] = [0, 100, 101, 110, 200, 201, 900, 901];
const USER_SOURCES: [i32; 8] = [0, 10, 11, 100, 101, 200, 201, 900];
const NOTIFICATION_STYLES: [i32; 20] = [
    34, 200, 201, 202, 210, 211, 212, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 250, 251,
    252,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Condition,
    Effect,
    Trigger,
    Addon,
    Selector,
    Variable,
}


#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Box {
    pub piece: String,
    pub class: String,
    pub options: Vec<i32>,
    pub config: String,
    pub items: Vec<String>,
    pub second_items: Vec<String>,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub delay: Option<i32>,
    pub quantifier: Option<i32>,
    pub filter: Option<bool>,
    pub inverse: Option<bool>,
    pub variable_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Wired {
    pub conditions: Vec<Box>,
    pub effects: Vec<Box>,
    pub triggers: Vec<Box>,
    pub addons: Vec<Box>,
    pub selectors: Vec<Box>,
    pub variables: Vec<Box>,
    pub variables_map: BTreeMap<String, String>,
}

impl Wired {
    pub fn is_empty(&self) -> bool {
        self.conditions.is_empty()
            && self.effects.is_empty()
            && self.triggers.is_empty()
            && self.addons.is_empty()
            && self.selectors.is_empty()
            && self.variables.is_empty()
            && self.variables_map.is_empty()
    }

    fn lists(&self) -> [&Vec<Box>; 6] {
        [
            &self.conditions,
            &self.effects,
            &self.triggers,
            &self.addons,
            &self.selectors,
            &self.variables,
        ]
    }

    pub fn boxes(&self) -> usize {
        self.lists().iter().map(|list| list.len()).sum()
    }

    pub fn prune(&self, pieces: &[Piece]) -> Wired {
        let keys: BTreeMap<&str, &str> = pieces
            .iter()
            .filter_map(|piece| Some((piece.key.as_deref()?, piece.code.as_str())))
            .collect();
        let original_ids: BTreeSet<String> = self
            .variables
            .iter()
            .filter_map(|entry| entry.variable_id.clone())
            .collect();
        let variables: Vec<Box> = self
            .variables
            .iter()
            .filter(|entry| {
                keys.get(entry.piece.as_str()) == Some(&entry.class.as_str())
                    && self
                        .variables_map
                        .get(&entry.config)
                        .is_some_and(|id| entry.variable_id.as_deref() == Some(id.as_str()))
            })
            .cloned()
            .collect();
        let kept_ids: BTreeSet<String> = variables
            .iter()
            .filter_map(|entry| entry.variable_id.clone())
            .collect();
        let kept_names: BTreeSet<String> =
            variables.iter().map(|entry| entry.config.clone()).collect();
        let mut map: BTreeMap<String, String> = self
            .variables_map
            .iter()
            .filter(|(_, id)| !original_ids.contains(*id) || kept_ids.contains(*id))
            .map(|(name, id)| (name.clone(), id.clone()))
            .collect();
        for (name, id) in &self.variables_map {
            if kept_ids.contains(id) {
                map.entry(name.clone()).or_insert_with(|| id.clone());
            }
        }
        let values: BTreeSet<String> = map.values().cloned().collect();
        let keep = |entry: &Box| {
            keys.get(entry.piece.as_str()) == Some(&entry.class.as_str())
                && entry
                    .items
                    .iter()
                    .all(|item| keys.contains_key(item.as_str()))
                && entry
                    .second_items
                    .iter()
                    .all(|item| keys.contains_key(item.as_str()))
                && entry
                    .variable_ids
                    .iter()
                    .all(|id| is_fixed_variable(id) || values.contains(id))
                && entry
                    .variable_id
                    .as_ref()
                    .is_none_or(|id| values.contains(id))
        };
        let mut next = Wired {
            conditions: self
                .conditions
                .iter()
                .filter(|entry| keep(entry))
                .cloned()
                .collect(),
            effects: self
                .effects
                .iter()
                .filter(|entry| keep(entry))
                .cloned()
                .collect(),
            triggers: self
                .triggers
                .iter()
                .filter(|entry| keep(entry))
                .cloned()
                .collect(),
            addons: self
                .addons
                .iter()
                .filter(|entry| keep(entry))
                .cloned()
                .collect(),
            selectors: self
                .selectors
                .iter()
                .filter(|entry| keep(entry))
                .cloned()
                .collect(),
            variables,
            variables_map: BTreeMap::new(),
        };
        let used: BTreeSet<String> = next
            .lists()
            .iter()
            .flat_map(|list| list.iter())
            .flat_map(|entry| {
                entry
                    .variable_ids
                    .iter()
                    .cloned()
                    .chain(entry.variable_id.iter().cloned())
            })
            .collect();
        map.retain(|name, id| kept_names.contains(name) || used.contains(id));
        next.variables_map = map;
        next
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Input {
    pub triggers: Vec<BoxInput>,
    pub effects: Vec<BoxInput>,
    pub conditions: Vec<BoxInput>,
    pub addons: Vec<BoxInput>,
    pub selectors: Vec<BoxInput>,
    pub variables: Vec<BoxInput>,
    #[serde(alias = "variablesMap")]
    pub variables_map: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BoxInput {
    #[serde(alias = "wiredId", alias = "id")]
    pub r#box: String,
    pub options: Vec<i32>,
    pub config: String,
    pub items: Vec<String>,
    pub second_items: Vec<String>,
    pub furni_sources: Vec<i32>,
    pub user_sources: Vec<i32>,
    pub variable_ids: Vec<String>,
    pub delay: Option<i32>,
    pub quantifier: Option<i32>,
    pub filter: Option<bool>,
    pub inverse: Option<bool>,
    pub variable_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigRule {
    Empty,
    Text(usize),
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemsRule {
    None,
    Required,
    Optional,
}

include!("wired_catalog.rs");

fn catalog_entry(code: &str) -> Option<&'static CatalogEntry> {
    CATALOG.binary_search_by_key(&code, |entry| entry.code).ok().map(|index| &CATALOG[index])
}

#[derive(Debug, Clone, Copy)]
struct Spec {
    family: Family,
    options: &'static [usize],
    config: ConfigRule,
    items: ItemsRule,
    variables: usize,
    furni_sources: bool,
    user_sources: bool,
    delay: bool,
    quantifier: bool,
    selector_options: bool,
    allow_second: bool,
}

#[allow(clippy::too_many_arguments)]
const fn spec(
    family: Family,
    options: &'static [usize],
    config: ConfigRule,
    items: ItemsRule,
    variables: usize,
    furni_sources: bool,
    user_sources: bool,
    delay: bool,
    quantifier: bool,
) -> Spec {
    Spec {
        family,
        options,
        config,
        items,
        variables,
        furni_sources,
        user_sources,
        delay,
        quantifier,
        selector_options: false,
        allow_second: false,
    }
}

const fn selector(options: &'static [usize], items: ItemsRule) -> Spec {
    Spec {
        family: Family::Selector,
        options,
        config: ConfigRule::Empty,
        items,
        variables: 0,
        furni_sources: false,
        user_sources: false,
        delay: false,
        quantifier: false,
        selector_options: true,
        allow_second: false,
    }
}

fn class_spec(code: &str) -> Option<Spec> {
    use ConfigRule::{Empty, Name, Text};
    use Family::{Addon, Condition, Effect, Trigger, Variable};
    use ItemsRule::{None, Optional, Required};
    let known = match code {
        "wf_trg_click_furni" => spec(Trigger, &[0], Empty, Required, 0, true, false, false, false),
        "wf_trg_click_tile" => spec(Trigger, &[0], Empty, Required, 0, true, false, false, false),
        "wf_trg_click_user" => spec(Trigger, &[2], Empty, None, 0, false, false, false, false),
        "wf_trg_enter_room" | "wf_trg_leave_room" => {
            spec(Trigger, &[0], Empty, None, 0, false, false, false, false)
        }
        "wf_trg_says_something" => spec(
            Trigger,
            &[3],
            Text(1000),
            None,
            0,
            false,
            false,
            false,
            false,
        ),
        "wf_trg_periodically" => spec(Trigger, &[1], Empty, None, 0, false, false, false, false),
        "wf_trg_stuff_state" => spec(Trigger, &[1], Empty, Required, 0, true, false, false, false),
        "wf_trg_recv_signal" => spec(Trigger, &[0], Empty, Required, 0, true, false, false, false),
        "wf_cnd_actor_in_team" => spec(Condition, &[1], Empty, None, 0, false, true, false, true),
        "wf_cnd_stuff_is" => spec(
            Condition,
            &[0],
            Empty,
            Required,
            0,
            true,
            false,
            false,
            true,
        ),
        "wf_cnd_has_var" | "wf_cnd_neg_has_var" => {
            spec(Condition, &[1], Empty, None, 1, true, true, false, true)
        }
        "wf_cnd_var_val_match" => spec(Condition, &[7], Empty, None, 2, true, true, false, true),
        "wf_cnd_slc_quantity" => spec(Condition, &[3], Empty, None, 0, true, true, false, true),
        "wf_cnd_actor_dir" => spec(Condition, &[1], Empty, None, 0, false, true, false, true),
        "wf_cnd_time_more_than" => spec(Condition, &[1], Empty, None, 0, false, false, false, true),
        "wf_slc_furni_picks" => selector(&[0], Required),
        "wf_slc_furni_signal" | "wf_slc_users_signal" => selector(&[0], None),
        "wf_act_toggle_state" => spec(Effect, &[1], Empty, Optional, 0, true, false, true, false),
        "wf_act_move_rotate" => spec(Effect, &[2], Empty, Optional, 0, true, false, true, false),
        "wf_act_show_message" => spec(Effect, &[3], Text(200), None, 0, false, true, true, false),
        "wf_act_give_score" => spec(Effect, &[2], Empty, None, 0, false, true, true, false),
        "wf_act_change_var_val" => spec(Effect, &[7], Empty, None, 2, true, true, true, false),
        "wf_act_remove_var" => spec(Effect, &[1], Empty, None, 1, true, true, true, false),
        "wf_act_give_var" => spec(Effect, &[7], Empty, None, 2, true, true, true, false),
        "wf_act_freeze" => spec(Effect, &[2], Empty, None, 0, false, true, true, false),
        "wf_act_reset_timers" => spec(Effect, &[0], Empty, None, 0, false, false, true, false),
        "wf_xtra_exec_in_order" | "wf_xtra_unseen" => {
            spec(Addon, &[0], Empty, None, 0, false, false, false, false)
        }
        "wf_var_room" => spec(Variable, &[1], Name, None, 0, false, false, false, false),
        "wf_var_user" => spec(Variable, &[2], Name, None, 0, false, false, false, false),
        "wf_var_furni" => spec(Variable, &[2], Name, None, 0, false, false, false, false),
        "wf_var_context" => spec(Variable, &[1], Name, None, 0, false, false, false, false),
        _ => {
            let entry = catalog_entry(code)?;
            return Some(Spec {
                family: entry.family,
                options: entry.option_counts,
                config: entry.config,
                items: ItemsRule::Optional,
                variables: entry.variables,
                furni_sources: true,
                user_sources: true,
                delay: entry.family == Family::Effect,
                quantifier: entry.family == Family::Condition,
                selector_options: entry.family == Family::Selector,
                allow_second: true,
            });
        }
    };
    Some(known)
}

fn is_fixed_variable(id: &str) -> bool {
    id.is_empty() || id == "0" || id == NO_VARIABLE || id.starts_with('-') || id.starts_with('~')
}

fn in_list(value: i32, list: &[i32]) -> bool {
    list.contains(&value)
}

fn options_valid(code: &str, options: &[i32]) -> bool {
    let at = |index: usize| options.get(index).copied();
    match code {
        "wf_trg_click_user" => {
            at(0).is_some_and(|value| (0..=1).contains(&value))
                && at(1).is_some_and(|value| (0..=1).contains(&value))
        }
        "wf_trg_says_something" => {
            at(0).is_some_and(|value| (0..=1).contains(&value))
                && at(1).is_some_and(|value| (0..=2).contains(&value))
                && at(2).is_some_and(|value| (0..=1).contains(&value))
        }
        "wf_trg_periodically" => at(0).is_some_and(|value| (1..=120).contains(&value)),
        "wf_trg_stuff_state" => at(0).is_some_and(|value| (0..=1).contains(&value)),
        "wf_cnd_actor_in_team" => at(0).is_some_and(|value| (1..=4).contains(&value)),
        "wf_cnd_has_var" | "wf_cnd_neg_has_var" => {
            at(0).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
        }
        "wf_cnd_var_val_match" => {
            at(0).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
                && at(1).is_some_and(|value| (0..=5).contains(&value))
                && at(2).is_some_and(|value| matches!(value, 0 | 1))
                && at(3).is_some_and(|value| matches!(value, -1 | 0))
                && at(5).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
                && at(6).is_some_and(|value| matches!(value, 0 | 1))
        }
        "wf_cnd_slc_quantity" => {
            at(0).is_some_and(|value| matches!(value, 0 | 1))
                && at(1).is_some_and(|value| (0..=100).contains(&value))
                && at(2).is_some_and(|value| (0..=2).contains(&value))
        }
        "wf_cnd_actor_dir" => at(0).is_some_and(|value| (1..=255).contains(&value)),
        "wf_cnd_time_more_than" => at(0).is_some_and(|value| (1..=1200).contains(&value)),
        "wf_act_toggle_state" => at(0).is_some_and(|value| matches!(value, 0 | 1)),
        "wf_act_move_rotate" => {
            at(0).is_some_and(|value| (0..=11).contains(&value))
                && at(1).is_some_and(|value| (0..=3).contains(&value))
        }
        "wf_act_show_message" => {
            at(0).is_some_and(|value| matches!(value, 0 | 1))
                && at(1).is_some_and(|value| in_list(value, &NOTIFICATION_STYLES))
                && at(2).is_some_and(|value| matches!(value, -1..=2))
        }
        "wf_act_give_score" => {
            at(0).is_some_and(|value| value != 0 && (-1000..=1000).contains(&value))
                && at(1).is_some_and(|value| (0..=10).contains(&value))
        }
        "wf_act_change_var_val" => {
            at(0).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
                && at(1).is_some_and(|value| {
                    (0..=6).contains(&value) || matches!(value, 40 | 41 | 50 | 60 | 100..=105 | 110)
                })
                && at(2).is_some_and(|value| matches!(value, 0 | 1))
                && at(3).is_some_and(|value| matches!(value, -1 | 0))
                && at(5).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
                && at(6).is_some_and(|value| matches!(value, 0 | 1))
        }
        "wf_act_remove_var" => at(0).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1)),
        "wf_act_give_var" => {
            at(0).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
                && at(1).is_some_and(|value| matches!(value, -1 | 0))
                && at(3).is_some_and(|value| matches!(value, 0 | 1))
                && at(4).is_some_and(|value| matches!(value, 0 | 1))
                && at(5).is_some_and(|value| matches!(value, -20 | -10 | 0 | 1))
                && at(6).is_some_and(|value| matches!(value, 0 | 1))
        }
        "wf_act_freeze" => {
            at(0).is_some_and(|value| (0..=4).contains(&value))
                && at(1).is_some_and(|value| (0..=1).contains(&value))
        }
        "wf_var_room" => at(0).is_some_and(|value| matches!(value, 1 | 10 | 11)),
        "wf_var_user" => {
            at(0).is_some_and(|value| matches!(value, 0 | 10 | 11))
                && at(1).is_some_and(|value| matches!(value, 0 | 1))
        }
        "wf_var_furni" => {
            at(0).is_some_and(|value| matches!(value, 0 | 1))
                && at(1).is_some_and(|value| matches!(value, 1 | 10))
        }
        "wf_var_context" => at(0).is_some_and(|value| matches!(value, 0 | 1)),
        _ => catalog_entry(code).is_none_or(|entry| {
            entry.options.iter().enumerate().all(|(at, rule)| rule.allows(options[at]))
        }),
    }
}

fn target_defaults(code: &str, options: &[i32]) -> (Vec<i32>, Vec<i32>) {
    let option = |index: usize| options.get(index).copied().unwrap_or(0);
    match code {
        "wf_trg_click_furni"
        | "wf_trg_click_tile"
        | "wf_trg_stuff_state"
        | "wf_trg_recv_signal"
        | "wf_cnd_stuff_is"
        | "wf_slc_furni_picks"
        | "wf_act_toggle_state"
        | "wf_act_move_rotate" => (vec![100], Vec::new()),
        "wf_act_show_message" | "wf_act_give_score" | "wf_act_freeze" | "wf_cnd_actor_in_team" => {
            (Vec::new(), vec![0])
        }
        "wf_cnd_has_var" | "wf_cnd_neg_has_var" => match option(0) {
            0 => (vec![0], Vec::new()),
            1 => (Vec::new(), vec![0]),
            _ => (Vec::new(), Vec::new()),
        },
        "wf_cnd_var_val_match" => match option(0) {
            0 => (vec![0], Vec::new()),
            1 => (Vec::new(), vec![0]),
            _ => (Vec::new(), Vec::new()),
        },
        "wf_cnd_slc_quantity" => match option(0) {
            1 => (Vec::new(), vec![200]),
            _ => (vec![200], Vec::new()),
        },
        "wf_act_change_var_val" | "wf_act_remove_var" | "wf_act_give_var" => match option(0) {
            0 => (vec![0], Vec::new()),
            1 => (Vec::new(), vec![0]),
            _ => (Vec::new(), Vec::new()),
        },
        _ => catalog_entry(code).map_or_else(|| (Vec::new(), Vec::new()), |entry| {
            (entry.default_furni.into_iter().collect(), entry.default_user.into_iter().collect())
        }),
    }
}

fn normalize_config(rule: ConfigRule, config: &str) -> Option<String> {
    let trimmed = config.trim();
    match rule {
        ConfigRule::Empty => trimmed.is_empty().then(String::new),
        ConfigRule::Text(max) => {
            let text = trimmed.replace(['\r', '\n'], " ");
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            (!text.is_empty() && text.chars().count() <= max).then_some(text)
        }
        ConfigRule::Name => {
            let name = trimmed.to_owned();
            (!name.is_empty() && name.chars().count() <= 40).then_some(name)
        }
    }
}

fn check_variables(
    code: &str,
    variable_ids: &mut [String],
    map: &BTreeMap<String, String>,
    expected: usize,
) -> bool {
    let lookup = |raw: &str| -> Option<String> {
        let id = raw.trim();
        if id.is_empty() {
            return None;
        }
        if let Some(known) = map.get(id) {
            return Some(known.clone());
        }
        if map.values().any(|value| value == id) {
            return Some(id.to_owned());
        }
        is_fixed_variable(id).then(|| id.to_owned())
    };
    for id in variable_ids.iter_mut() {
        let Some(normalized) = lookup(id) else {
            return false;
        };
        *id = normalized;
    }
    let real = |id: &String| !is_fixed_variable(id);
    match code {
        "wf_cnd_has_var" | "wf_cnd_neg_has_var" | "wf_act_remove_var" => {
            variable_ids.len() == 1 && real(&variable_ids[0])
        }
        "wf_cnd_var_val_match" | "wf_act_change_var_val" | "wf_act_give_var" => {
            variable_ids.len() == 2 && real(&variable_ids[0])
        }
        _ if expected == 0 => variable_ids.is_empty(),
        _ => variable_ids.len() == expected && variable_ids.first().is_none_or(real),
    }
}

pub fn parse(input: &Input, pieces: &[Piece]) -> (Wired, usize) {
    let mut dropped = 0usize;
    let keys: BTreeMap<&str, &Piece> = pieces
        .iter()
        .filter_map(|piece| Some((piece.key.as_deref()?, piece)))
        .collect();
    let mut map: BTreeMap<String, String> = input
        .variables_map
        .iter()
        .map(|(name, id)| (name.trim().to_owned(), id.trim().to_owned()))
        .filter(|(name, id)| !name.is_empty() && name.chars().count() <= 40 && !id.is_empty())
        .collect();
    let mut names: BTreeSet<String> = map.keys().cloned().collect();
    let mut ids: BTreeSet<String> = map.values().cloned().collect();
    let mut next_id = 1i32;
    for entry in &input.variables {
        let Some(piece) = keys.get(entry.r#box.trim()).copied() else {
            continue;
        };
        let Some(spec) = class_spec(&piece.code) else {
            continue;
        };
        if spec.family != Family::Variable
            || entry.config.trim().is_empty()
            || entry.config.trim().chars().count() > 40
        {
            continue;
        }
        let name = entry.config.trim().to_owned();
        if map.contains_key(&name) || !names.insert(name.clone()) {
            continue;
        }
        while ids.contains(&next_id.to_string()) {
            next_id += 1;
        }
        let id = next_id.to_string();
        ids.insert(id.clone());
        map.insert(name, id);
    }
    let mut wired = Wired {
        variables_map: map.clone(),
        ..Wired::default()
    };
    let mut used_pieces: BTreeSet<String> = BTreeSet::new();
    let mut declared: BTreeSet<String> = BTreeSet::new();
    let mut total = 0usize;
    let mut accept = |family: Family,
                      entry: &BoxInput,
                      wired: &mut Wired,
                      used: &mut BTreeSet<String>|
     -> bool {
        let piece_key = entry.r#box.trim();
        let Some(piece) = keys.get(piece_key).copied() else {
            return false;
        };
        let code = piece.code.as_str();
        let Some(spec) = class_spec(code) else {
            return false;
        };
        if spec.family != family || !used.insert(piece_key.to_owned()) {
            return false;
        }
        if !spec.options.contains(&entry.options.len()) || !options_valid(code, &entry.options) {
            return false;
        }
        let Some(config) = normalize_config(spec.config, &entry.config) else {
            return false;
        };
        if entry.items.len() > MOST_ITEMS
            || (spec.items == ItemsRule::None && !entry.items.is_empty())
        {
            return false;
        }
        if spec.items == ItemsRule::Required && entry.items.is_empty() {
            return false;
        }
        if entry.second_items.len() > MOST_ITEMS
            || (!spec.allow_second && !entry.second_items.is_empty())
        {
            return false;
        }
        let items: Vec<String> = entry
            .items
            .iter()
            .map(|item| item.trim().to_owned())
            .collect();
        if items.iter().any(|item| !keys.contains_key(item.as_str())) {
            return false;
        }
        let second_items: Vec<String> = entry
            .second_items
            .iter()
            .map(|item| item.trim().to_owned())
            .collect();
        if second_items.iter().any(|item| !keys.contains_key(item.as_str())) {
            return false;
        }
        if !spec.furni_sources && !entry.furni_sources.is_empty() {
            return false;
        }
        if !spec.user_sources && !entry.user_sources.is_empty() {
            return false;
        }
        if entry
            .furni_sources
            .iter()
            .any(|source| !FURNI_SOURCES.contains(source))
        {
            return false;
        }
        if entry
            .user_sources
            .iter()
            .any(|source| !USER_SOURCES.contains(source))
        {
            return false;
        }
        let mut variable_ids = entry.variable_ids.clone();
        if spec.variables == 0 && !variable_ids.is_empty() {
            return false;
        }
        if spec.variables > 0 {
            if !check_variables(code, &mut variable_ids, &map, spec.variables) {
                return false;
            }
            let expects_variable = match code {
                "wf_cnd_var_val_match" | "wf_act_change_var_val" => {
                    Some(entry.options.get(2).copied().unwrap_or(0) != 0)
                }
                "wf_act_give_var" => Some(entry.options.get(4).copied().unwrap_or(0) != 0),
                _ => None,
            };
            if let Some(expects_variable) = expects_variable
                && variable_ids.len() == 2
                && expects_variable == is_fixed_variable(&variable_ids[1])
            {
                return false;
            }
        }
        let delay = if spec.delay {
            let value = entry.delay.unwrap_or(0);
            if !(0..=60000).contains(&value) {
                return false;
            }
            Some(value)
        } else {
            if entry.delay.is_some() {
                return false;
            }
            None
        };
        let quantifier = if spec.quantifier {
            let value = entry.quantifier.unwrap_or(0);
            if !(0..=1).contains(&value) {
                return false;
            }
            Some(value)
        } else {
            if entry.quantifier.is_some() {
                return false;
            }
            None
        };
        let (filter, inverse) = if spec.selector_options {
            (
                Some(entry.filter.unwrap_or(false)),
                Some(entry.inverse.unwrap_or(false)),
            )
        } else {
            if entry.filter.is_some() || entry.inverse.is_some() {
                return false;
            }
            (None, None)
        };
        let (default_furni, default_users) = target_defaults(code, &entry.options);
        let furni_sources = if entry.furni_sources.is_empty() {
            default_furni
        } else {
            entry.furni_sources.clone()
        };
        let user_sources = if entry.user_sources.is_empty() {
            default_users
        } else {
            entry.user_sources.clone()
        };
        let variable_id = if family == Family::Variable {
            let Some(id) = map.get(&config) else {
                return false;
            };
            if let Some(given) = entry.variable_id.as_deref() {
                let given = given.trim();
                if !given.is_empty() && given != id {
                    return false;
                }
            }
            Some(id.clone())
        } else {
            None
        };
        if family == Family::Variable && !declared.insert(config.clone()) {
            return false;
        }
        let kept = Box {
            piece: piece_key.to_owned(),
            class: code.to_owned(),
            options: entry.options.clone(),
            config,
            items,
            second_items,
            furni_sources,
            user_sources,
            variable_ids,
            delay,
            quantifier,
            filter,
            inverse,
            variable_id,
        };
        match family {
            Family::Condition => wired.conditions.push(kept),
            Family::Effect => wired.effects.push(kept),
            Family::Trigger => wired.triggers.push(kept),
            Family::Addon => wired.addons.push(kept),
            Family::Selector => wired.selectors.push(kept),
            Family::Variable => wired.variables.push(kept),
        }
        true
    };
    for (family, entries) in [
        (Family::Condition, &input.conditions),
        (Family::Effect, &input.effects),
        (Family::Trigger, &input.triggers),
        (Family::Addon, &input.addons),
        (Family::Selector, &input.selectors),
        (Family::Variable, &input.variables),
    ] {
        for entry in entries {
            if total >= MOST_BOXES {
                dropped += 1;
                continue;
            }
            total += 1;
            if !accept(family, entry, &mut wired, &mut used_pieces) {
                dropped += 1;
            }
        }
    }
    let referenced: BTreeSet<String> = wired
        .lists()
        .iter()
        .flat_map(|list| list.iter())
        .flat_map(|entry| {
            entry
                .variable_ids
                .iter()
                .cloned()
                .chain(entry.variable_id.iter().cloned())
        })
        .collect();
    wired.variables_map.retain(|_, id| referenced.contains(id));
    (wired, dropped)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct BoxOut {
    wired_id: i32,
    options: Vec<i32>,
    config: String,
    items: Vec<i32>,
    second_items: Vec<i32>,
    furni_sources: Vec<i32>,
    user_sources: Vec<i32>,
    variable_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    delay: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quantifier: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    filter: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inverse: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    variable_id: Option<String>,
}

#[derive(Debug, Default, Serialize)]
struct WiredOut {
    conditions: Vec<BoxOut>,
    effects: Vec<BoxOut>,
    triggers: Vec<BoxOut>,
    addons: Vec<BoxOut>,
    selectors: Vec<BoxOut>,
    variables: Vec<BoxOut>,
    variables_map: BTreeMap<String, String>,
}

pub fn export_json(pieces: &[Piece], wired: &Wired) -> Option<String> {
    if wired.is_empty() {
        return None;
    }
    let ids: BTreeMap<&str, i32> = pieces
        .iter()
        .enumerate()
        .filter_map(|(index, piece)| Some((piece.key.as_deref()?, index as i32 + 1)))
        .collect();
    let convert = |entries: &[Box]| -> Vec<BoxOut> {
        entries
            .iter()
            .filter_map(|entry| {
                let wired_id = *ids.get(entry.piece.as_str())?;
                let resolve = |keys: &[String]| {
                    keys.iter()
                        .filter_map(|key| ids.get(key.as_str()).copied())
                        .collect::<Vec<_>>()
                };
                Some(BoxOut {
                    wired_id,
                    options: entry.options.clone(),
                    config: entry.config.clone(),
                    items: resolve(&entry.items),
                    second_items: resolve(&entry.second_items),
                    furni_sources: entry.furni_sources.clone(),
                    user_sources: entry.user_sources.clone(),
                    variable_ids: entry.variable_ids.clone(),
                    delay: entry.delay,
                    quantifier: entry.quantifier,
                    filter: entry.filter,
                    inverse: entry.inverse,
                    variable_id: entry.variable_id.clone(),
                })
            })
            .collect()
    };
    let out = WiredOut {
        conditions: convert(&wired.conditions),
        effects: convert(&wired.effects),
        triggers: convert(&wired.triggers),
        addons: convert(&wired.addons),
        selectors: convert(&wired.selectors),
        variables: convert(&wired.variables),
        variables_map: wired.variables_map.clone(),
    };
    serde_json::to_string(&out).ok()
}


pub fn label(code: &str) -> Option<&'static str> {
    SUPPORTED
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, name)| *name)
}

const CATALOG_MD: &str = include_str!("wired_catalog.md");

pub fn reference(words: &str) -> String {
    let query = words.trim().to_lowercase();
    let terms: Vec<&str> = query.split_whitespace().filter(|term| !term.is_empty()).collect();
    let mut found = Vec::new();
    for line in CATALOG_MD.lines().filter(|line| line.starts_with("- `")) {
        let lower = line.to_lowercase();
        if terms.iter().all(|term| lower.contains(term)) {
            found.push(line);
            if found.len() >= 16 {
                break;
            }
        }
    }
    if found.is_empty() {
        "No wired class matches. Search by purpose or class code: timer, button, message, score, variable, freeze, move, teleport.".to_owned()
    } else {
        found.join("\n")
    }
}
