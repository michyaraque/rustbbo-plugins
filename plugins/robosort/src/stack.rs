use plugins::prelude::*;

use crate::boxes::{Kind, Side, hundredths, place_of};

/// What the hotel rounds.
const CLOSE_ENOUGH: i32 = 1;

/// A wired box, as it is now. Its heights are in hundredths of a tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Boxed {
    pub id: FurniId,
    pub kind: Kind,
    pub altitude: i32,
    pub height: i32,
    pub direction: Direction,
    pub directions: Vec<Direction>,
}

impl Boxed {
    pub fn of(furni: &Furni) -> Option<Self> {
        let kind = Kind::of(&furni.class.code)?;
        let shape = furni.class.shape().unwrap_or_default();
        Some(Self {
            id: furni.id,
            kind,
            altitude: hundredths(furni.height),
            height: hundredths(shape.height),
            direction: furni.direction,
            directions: shape.directions,
        })
    }

    fn turn_to(&self, side: Side) -> Option<(FurniId, usize)> {
        let place = place_of(side, &self.directions)?;
        (self.directions[place] != self.direction).then_some((self.id, place))
    }
}

/// The boxes of a tile from the floor up, and the height where the lowest one goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stack {
    pub boxes: Vec<Boxed>,
    pub base: i32,
}

impl Stack {
    pub fn at(tile: Tile) -> Self {
        let floor = Room.floor_height(tile).map_or(0, hundredths);
        Self::of(&Furniture.near(tile, 0), floor)
    }

    /// A stack over something else stays on it.
    pub fn of(furni: &[Furni], floor: i32) -> Self {
        let mut boxes: Vec<Boxed> = furni.iter().filter_map(Boxed::of).collect();
        boxes.sort_by_key(|boxed| boxed.altitude);
        let lowest = boxes.first().map_or(floor, |boxed| boxed.altitude);
        let is_over_something =
            furni.iter().any(|furni| !furni.id.on_wall && Kind::of(&furni.class.code).is_none() && hundredths(furni.height) <= lowest);
        Self { boxes, base: if is_over_something { lowest.max(floor) } else { floor } }
    }

    pub fn has(&self, id: FurniId) -> bool {
        self.boxes.iter().any(|boxed| boxed.id == id)
    }

    fn piled(&self, boxes: &[&Boxed]) -> Plan {
        let mut altitude = self.base;
        let place = |boxed: &&Boxed| {
            altitude += boxed.height;
            (boxed.id, altitude - boxed.height)
        };
        Plan { altitudes: boxes.iter().map(place).collect(), turns: Vec::new() }
    }

    /// Each kind with its own, and the ones of a kind as they were.
    pub fn sorted(&self, order: &[Kind]) -> Plan {
        let mut boxes: Vec<&Boxed> = self.boxes.iter().collect();
        boxes.sort_by_key(|boxed| order.iter().position(|&kind| kind == boxed.kind));
        self.piled(&boxes)
    }

    /// One of them so many places up, or down. Nothing when it cannot go any further.
    pub fn moved(&self, id: FurniId, places: i32) -> Option<Plan> {
        let from = self.boxes.iter().position(|boxed| boxed.id == id)?;
        let to = (from as i32).saturating_add(places).clamp(0, self.boxes.len() as i32 - 1) as usize;
        let mut boxes: Vec<&Boxed> = self.boxes.iter().collect();
        let moved = boxes.remove(from);
        boxes.insert(to, moved);
        (to != from).then(|| self.piled(&boxes))
    }

    /// As it will be when a plan is done.
    pub fn after(mut self, plan: &Plan) -> Self {
        for (id, altitude) in &plan.altitudes {
            self.boxes.iter_mut().filter(|boxed| boxed.id == *id).for_each(|boxed| boxed.altitude = *altitude);
        }
        self.boxes.sort_by_key(|boxed| boxed.altitude);
        self
    }

    /// All of them to a side, each one at the height it has.
    pub fn turned(&self, side: Side) -> Plan {
        Plan { turns: self.boxes.iter().filter_map(|boxed| boxed.turn_to(side)).collect(), ..self.kept() }
    }

    pub fn turned_one(&self, id: FurniId, side: Side) -> Vec<(FurniId, usize)> {
        self.boxes.iter().filter(|boxed| boxed.id == id).filter_map(|boxed| boxed.turn_to(side)).collect()
    }

    /// To put each box back as it is now.
    pub fn as_it_is(&self) -> Plan {
        let place = |boxed: &Boxed| Some((boxed.id, boxed.directions.iter().position(|&direction| direction == boxed.direction)?));
        Plan { turns: self.boxes.iter().filter_map(place).collect(), ..self.kept() }
    }

    pub fn kept(&self) -> Plan {
        Plan { altitudes: self.boxes.iter().map(|boxed| (boxed.id, boxed.altitude)).collect(), turns: Vec::new() }
    }
}

/// How a stack has to be.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub altitudes: Vec<(FurniId, i32)>,
    pub turns: Vec<(FurniId, usize)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Turn(FurniId, usize),
    Raise(FurniId, i32),
}

impl Step {
    pub fn id(self) -> FurniId {
        match self {
            Self::Turn(id, _) | Self::Raise(id, _) => id,
        }
    }
}

impl Plan {
    /// Whether it was made for these same boxes.
    pub fn is_of(&self, stack: &Stack) -> bool {
        self.altitudes.len() == stack.boxes.len() && self.altitudes.iter().all(|&(id, _)| stack.has(id))
    }

    /// What is left to do. A turned box goes to the top of its stack, so the turns go first.
    pub fn left(&self, stack: &Stack) -> Vec<Step> {
        let now = |id: FurniId| stack.boxes.iter().find(|boxed| boxed.id == id);
        let turns = self.turns.iter().filter(|&&(id, place)| {
            now(id).is_some_and(|boxed| boxed.directions.get(place).is_some_and(|&direction| direction != boxed.direction))
        });
        let raises =
            self.altitudes.iter().filter(|&&(id, altitude)| now(id).is_some_and(|boxed| (boxed.altitude - altitude).abs() > CLOSE_ENOUGH));
        turns.map(|&(id, place)| Step::Turn(id, place)).chain(raises.map(|&(id, altitude)| Step::Raise(id, altitude))).collect()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::boxes::USUAL_ORDER;

    pub fn boxed(number: i32, kind: Kind, altitude: i32, height: i32) -> Boxed {
        let directions = vec![Direction::North, Direction::East];
        Boxed { id: number.into(), kind, altitude, height, direction: Direction::North, directions }
    }

    fn stack() -> Stack {
        let boxes = vec![
            boxed(1, Kind::Effect, 0, 65),
            boxed(2, Kind::Trigger, 65, 65),
            boxed(3, Kind::Effect, 130, 37),
            boxed(4, Kind::Condition, 167, 65),
        ];
        Stack { boxes, base: 0 }
    }

    fn told(plan: &Plan) -> Vec<(i32, i32)> {
        plan.altitudes.iter().map(|&(id, altitude)| (id.number, altitude)).collect()
    }

    #[test]
    fn each_kind_goes_with_its_own_and_keeps_its_order() {
        assert_eq!(told(&stack().sorted(&USUAL_ORDER)), [(2, 0), (4, 65), (1, 130), (3, 195)]);
        let raised = Stack { base: 200, ..stack() };
        assert_eq!(told(&raised.sorted(&USUAL_ORDER))[0], (2, 200));
    }

    #[test]
    fn a_box_goes_anywhere_in_its_stack() {
        assert_eq!(told(&stack().moved(1.into(), 1).expect("a place")), [(2, 0), (1, 65), (3, 130), (4, 167)]);
        assert_eq!(told(&stack().moved(4.into(), -9).expect("a place")), [(4, 0), (1, 65), (2, 130), (3, 195)]);
        assert_eq!((stack().moved(1.into(), -1), stack().moved(4.into(), 1), stack().moved(9.into(), 1)), (None, None, None));
    }

    #[test]
    fn a_box_can_go_on_before_the_hotel_has_answered() {
        let once = stack().moved(1.into(), 1).expect("a place");
        let twice = stack().after(&once).moved(1.into(), 1).expect("a place");
        assert_eq!(told(&twice), told(&stack().moved(1.into(), 2).expect("a place")));
    }

    #[test]
    fn only_what_is_not_as_it_should_is_left() {
        let mut stack = stack();
        let plan = stack.sorted(&USUAL_ORDER);
        assert_eq!(plan.left(&stack).len(), 4);
        for (id, altitude) in &plan.altitudes {
            stack.boxes.iter_mut().find(|boxed| boxed.id == *id).expect("a box").altitude = altitude + 1;
        }
        assert!(plan.left(&stack).is_empty(), "a hundredth is what the hotel rounds");
        let plan = stack.turned(Side::Right);
        assert_eq!(plan.left(&stack)[0], Step::Turn(1.into(), 1));
        stack.boxes[0].direction = Direction::East;
        stack.boxes[0].altitude = 900;
        assert!(plan.left(&stack).contains(&Step::Raise(1.into(), 131)), "it went to the top");
        assert!(stack.turned(Side::Left).turns == [(1.into(), 0)]);
    }

    #[test]
    fn what_was_turned_can_be_put_back() {
        let (before, mut stack) = (stack().as_it_is(), stack());
        assert!(before.left(&stack).is_empty());
        stack.boxes[0].direction = Direction::East;
        assert_eq!(before.left(&stack), [Step::Turn(1.into(), 0)]);
    }

    #[test]
    fn a_plan_is_only_good_for_the_boxes_it_was_made_for() {
        let (plan, mut stack) = (stack().sorted(&USUAL_ORDER), stack());
        assert!(plan.is_of(&stack));
        stack.boxes.pop();
        assert!(!plan.is_of(&stack));
    }

    #[test]
    fn a_stack_over_something_else_stays_on_it() {
        let furni = |number: i32, code: &str, height: f32| Furni {
            id: number.into(),
            class: FurniClass { code: code.into(), ..FurniClass::default() },
            height,
            ..Furni::default()
        };
        let _client = plugins::testing::Client::with(crate::Robosort::default());
        let (first, second) = (furni(1, "wf_trg_periodically", 1.0), furni(2, "wf_act_toggle_state", 1.65));
        assert_eq!(Stack::of(&[second.clone(), first.clone()], 0).base, 0);
        let over = Stack::of(&[second, furni(3, "block", 0.0), first], 0);
        assert_eq!((over.base, over.boxes[0].id.number, over.boxes.len()), (100, 1, 2));
    }
}
