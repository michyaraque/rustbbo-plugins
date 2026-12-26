/// Something the player can change, whose first value leaves the client as it is.
pub trait Setting {
    fn is_usual(&self) -> bool;
    fn forget(&mut self);
}

impl<T: Default + PartialEq> Setting for T {
    fn is_usual(&self) -> bool {
        *self == T::default()
    }

    fn forget(&mut self) {
        *self = T::default();
    }
}

/// A setting and how the player reads it.
pub type Named<'a> = (&'static str, &'a mut dyn Setting);

/// A part of the toolbox with settings.
pub trait Area {
    /// The ones that can be seen and undone in the last tab.
    fn settings(&mut self) -> Vec<Named<'_>>;
}
