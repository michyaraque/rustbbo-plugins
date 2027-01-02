use plugins::ui::{CanvasTouch, Gesture};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Feel {
    Still,
    Under,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    Band,
    Paper,
    Reset,
    Label,
    Shelf,
    Title,
    Below,
    Menu,
    Wardrobe(u32),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Mouse {
    at: Option<Place>,
    on: Option<u32>,
    is_down: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hand(Option<(u32, bool)>);

impl Mouse {
    pub fn follow(&mut self, place: Place, touch: Option<&CanvasTouch>) {
        if let Some(touch) = touch {
            self.go(place, touch.gesture, (touch.id, touch.over));
        }
    }

    fn go(&mut self, place: Place, gesture: Gesture, (id, over): (Option<u32>, Option<u32>)) {
        match gesture {
            Gesture::Left if self.at.is_some_and(|at| at != place) => {}
            Gesture::Left => *self = Self::default(),
            Gesture::Wheel(_) | Gesture::RightClicked => {}
            _ => *self = Self { at: Some(place), on: over, is_down: matches!(gesture, Gesture::Pressed | Gesture::Dragged) && over == id },
        }
    }

    pub fn is_at(&self, place: Place) -> bool {
        self.at == Some(place)
    }

    pub fn hand(&self, place: Place) -> Hand {
        Hand(self.on.filter(|_| self.is_at(place)).map(|id| (id, self.is_down)))
    }
}

impl Hand {
    pub fn on(&self, id: u32) -> Feel {
        match self.0 {
            Some((at, true)) if at == id => Feel::Down,
            Some((at, false)) if at == id => Feel::Under,
            _ => Feel::Still,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_pointer_leaves_for_another_place_is_not_under_it_any_more() {
        let mut mouse = Mouse { at: Some(Place::Reset), on: Some(5), is_down: false };
        mouse.go(Place::Paper, Gesture::Hovered, (None, None));
        assert!(!mouse.is_at(Place::Reset) && mouse.hand(Place::Reset).on(5) == Feel::Still);
        mouse.go(Place::Reset, Gesture::Left, (None, None));
        assert!(mouse.is_at(Place::Paper), "that comes late");
        mouse.go(Place::Paper, Gesture::Pressed, (Some(3), Some(3)));
        assert_eq!(mouse.hand(Place::Paper).on(3), Feel::Down);
        mouse.go(Place::Paper, Gesture::Left, (None, None));
        assert_eq!(mouse, Mouse::default());
    }
}
