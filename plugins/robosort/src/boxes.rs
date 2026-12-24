use plugins::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Choice)]
pub enum Kind {
    #[default]
    #[label("Triggers")]
    Trigger,
    #[label("Selectors")]
    Selector,
    #[label("Filters")]
    Filter,
    #[label("Conditions")]
    Condition,
    #[label("Add-ons")]
    Addon,
    #[label("Effects")]
    Effect,
    #[label("Variables")]
    Variable,
    #[label("Variable add-ons")]
    VariableExtra,
    #[label("Variable FX")]
    VariableFx,
}

const PREFIXES: [(&str, Kind); 13] = [
    ("wf_xtra_text_output_variable", Kind::Effect),
    ("wf_xtra_text_input_variable", Kind::Effect),
    ("wf_ltdproto_act_", Kind::Effect),
    ("wf_proto_cnd_", Kind::Condition),
    ("wf_proto_trg_", Kind::Trigger),
    ("wf_xtra_filter_", Kind::Filter),
    ("wf_xtra_varfx_", Kind::VariableFx),
    ("wf_xtra_var_", Kind::VariableExtra),
    ("wf_xtra_", Kind::Addon),
    ("wf_trg_", Kind::Trigger),
    ("wf_slc_", Kind::Selector),
    ("wf_cnd_", Kind::Condition),
    ("wf_act_", Kind::Effect),
];
const VARIABLE: &str = "wf_var_";

/// From the floor up.
pub const USUAL_ORDER: [Kind; 9] = [
    Kind::Trigger,
    Kind::Selector,
    Kind::Filter,
    Kind::Condition,
    Kind::Effect,
    Kind::Addon,
    Kind::Variable,
    Kind::VariableExtra,
    Kind::VariableFx,
];

impl Kind {
    pub fn of(code: &str) -> Option<Self> {
        if code.starts_with(VARIABLE) {
            return Some(Self::Variable);
        }
        PREFIXES.iter().find(|(prefix, _)| code.starts_with(prefix)).map(|(_, kind)| *kind)
    }

    /// One of them, to show its icon.
    pub fn example(self) -> &'static str {
        match self {
            Self::Trigger => "wf_trg_says_something",
            Self::Selector => "wf_slc_furni_area",
            Self::Filter => "wf_xtra_filter_furni",
            Self::Condition => "wf_cnd_match_snapshot",
            Self::Addon => "wf_xtra_exec_in_order",
            Self::Effect => "wf_act_toggle_state",
            Self::Variable => "wf_var_user",
            Self::VariableExtra => "wf_xtra_var_text_connector",
            Self::VariableFx => "wf_xtra_varfx_hp",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Trigger => "Triggers",
            Self::Selector => "Selectors",
            Self::Filter => "Filters",
            Self::Condition => "Conditions",
            Self::Addon => "Add-ons",
            Self::Effect => "Effects",
            Self::Variable => "Variables",
            Self::VariableExtra => "Variable add-ons",
            Self::VariableFx => "Variable FX",
        }
    }
}

pub fn hundredths(tiles: f32) -> i32 {
    (tiles * 100.0).round() as i32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Choice)]
pub enum Side {
    #[default]
    Left,
    Right,
}

/// The hotel turns a furni to one of the directions it has, by its place among them. A few boxes have theirs backwards.
pub fn place_of(side: Side, directions: &[Direction]) -> Option<usize> {
    let &[first, second] = directions else { return None };
    let is_backwards = (first, second) == (Direction::East, Direction::North);
    Some(usize::from((side == Side::Left) == is_backwards))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_is_known_by_its_code() {
        let kinds = [
            ("wf_trg_says_something", Kind::Trigger),
            ("wf_slc_furni_area", Kind::Selector),
            ("wf_xtra_filter_users", Kind::Filter),
            ("wf_xtra_exec_in_order", Kind::Addon),
            ("wf_xtra_text_output_username", Kind::Addon),
            ("wf_xtra_text_output_variable", Kind::Effect),
            ("wf_xtra_var_time_util", Kind::VariableExtra),
            ("wf_xtra_varfx_hp", Kind::VariableFx),
            ("wf_var_user", Kind::Variable),
            ("wf_proto_cnd_trggrer_on_frn", Kind::Condition),
        ];
        for (code, kind) in kinds {
            assert_eq!(Kind::of(code), Some(kind), "{code}");
        }
        assert!(["throne", "wf_storage_coins1", "wf_colortile", "wf_proto_pyramid"].iter().all(|code| Kind::of(code).is_none()));
    }

    #[test]
    fn the_example_of_a_kind_is_one_of_them() {
        assert!(USUAL_ORDER.iter().all(|&kind| Kind::of(kind.example()) == Some(kind)));
    }

    #[test]
    fn the_boxes_that_turn_backwards_are_found() {
        use Direction::*;
        for directions in [[North, East], [North, West], [East, West], [North, South]] {
            assert_eq!((place_of(Side::Left, &directions), place_of(Side::Right, &directions)), (Some(0), Some(1)));
        }
        assert_eq!((place_of(Side::Left, &[East, North]), place_of(Side::Right, &[East, North])), (Some(1), Some(0)));
        assert_eq!(place_of(Side::Left, &[East]), None);
    }
}
