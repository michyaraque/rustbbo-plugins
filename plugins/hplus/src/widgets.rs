use plugins::prelude::*;

/// A switch for something that is usually as the client has it, and what is chosen about it while it is on.
pub fn optional<T>(
    ui: &mut Ui,
    label: &str,
    value: &mut Option<T>,
    first: T,
    more: impl FnOnce(&mut Ui, &mut T),
) {
    let mut is_on = value.is_some();
    if ui.toggle(label, &mut is_on).changed() {
        *value = is_on.then_some(first);
    }
    if let Some(value) = value {
        more(ui, value);
    }
}

/// A colour of the player in the place of the usual one.
pub fn own_color(ui: &mut Ui, label: &str, value: &mut Option<Color>) {
    optional(ui, label, value, Color::BLUE, |ui, color| {
        ui.color("Colour", color);
    })
}

/// The words of a list written between square brackets.
pub fn words(list: &str) -> impl Iterator<Item = &str> {
    list.split('[')
        .filter_map(|item| item.split_once(']').map(|(word, _)| word))
        .map(str::trim)
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bracketed_list_has_its_words_without_blanks() {
        assert!(words("[trade] [ ][free gems]").eq(["trade", "free gems"]));
    }
}
