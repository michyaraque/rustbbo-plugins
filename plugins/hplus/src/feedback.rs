use std::cell::Cell;

use plugins::prelude::*;

thread_local! {
    static IS_QUIET: Cell<bool> = const { Cell::new(false) };
}

/// Whether the commands say what they have done.
pub fn be_quiet(is_quiet: bool) {
    IS_QUIET.set(is_quiet);
}

/// Shows a line that only the player sees.
pub fn tell(text: impl ToString) {
    if !IS_QUIET.get() {
        Chat.notice(text);
    }
}

/// Shows feedback from a button in the toolbox interface.
pub fn alert(text: impl ToString) {
    Notifications.alert("HPlus", text.to_string());
}

/// Turns something on or off from a command, and says how it is now.
pub fn switch(what: &str, value: &mut bool) {
    *value = !*value;
    let now = if *value { "on" } else { "off" };
    tell(format!(
        "{}: {}",
        Hotel.translate(what),
        Hotel.translate(now)
    ));
}
