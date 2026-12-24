use plugins::prelude::*;

use crate::stack::{Plan, Stack, Step};

/// The hotel does not take the moves any faster.
pub const PACE: Duration = Duration::from_millis(350);
const PATIENCE: u32 = 5;
const MOST_TRIES: u32 = 3;

/// How a stack goes on when somebody changes its boxes meanwhile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    Sorted,
    AsPlanned,
}

#[derive(Clone, Debug, PartialEq)]
struct Job {
    tile: Tile,
    goal: Goal,
    plan: Plan,
}

/// A step the hotel has not answered yet.
#[derive(Clone, Debug, PartialEq)]
struct Sent {
    step: Step,
    turns_waited: u32,
    tries: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Now {
    Send(Step),
    Wait,
    /// The hotel does not listen, so that stack is left as it is.
    GiveUp(Tile),
    Rest,
}

/// The stacks that are being arranged. The last one asked for goes first.
#[derive(Clone, Debug, Default)]
pub struct Worker {
    jobs: Vec<Job>,
    sent: Vec<Sent>,
}

impl Worker {
    pub fn stacks_left(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    pub fn plan_of(&self, tile: Tile) -> Option<&Plan> {
        self.jobs.iter().find(|job| job.tile == tile).map(|job| &job.plan)
    }

    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// What was left to turn in that stack goes on.
    pub fn arrange(&mut self, tile: Tile, goal: Goal, mut plan: Plan) {
        if let Some(at) = self.jobs.iter().position(|job| job.tile == tile) {
            let old = self.jobs.remove(at);
            let has_turn = |id: FurniId, plan: &Plan| plan.turns.iter().any(|&(other, _)| other == id);
            let turns: Vec<_> = old.plan.turns.into_iter().filter(|&(id, _)| !has_turn(id, &plan)).collect();
            plan.turns.extend(turns);
        }
        self.jobs.push(Job { tile, goal, plan });
    }

    /// Runs once for each move there is time for. `look` says how a stack is now, and `sort` how it has to be. While the hotel
    /// answers for one stack the others go on, and what has not been tried yet goes before what is tried again.
    pub fn next(&mut self, look: impl Fn(Tile) -> Stack, sort: impl Fn(&Stack) -> Plan) -> Now {
        self.sent.iter_mut().for_each(|sent| sent.turns_waited += 1);
        let mut late = None;
        for at in (0..self.jobs.len()).rev() {
            let job = &mut self.jobs[at];
            let (tile, stack) = (job.tile, look(job.tile));
            job.fit(&stack, &sort);
            let left = job.plan.left(&stack);
            self.sent.retain(|sent| !stack.has(sent.step.id()) || left.contains(&sent.step));
            if left.is_empty() {
                self.jobs.remove(at);
                continue;
            }
            let is_turning = |id: FurniId| left.iter().any(|step| matches!(step, Step::Turn(turned, _) if *turned == id));
            for &step in left.iter().filter(|step| !matches!(step, Step::Raise(id, _) if is_turning(*id))) {
                let Some(sent) = self.sent.iter().find(|sent| sent.step == step) else {
                    self.sent.push(Sent { step, turns_waited: 0, tries: 1 });
                    return Now::Send(step);
                };
                if sent.turns_waited >= PATIENCE && sent.tries == MOST_TRIES {
                    self.jobs.remove(at);
                    self.sent.retain(|sent| !stack.has(sent.step.id()));
                    return Now::GiveUp(tile);
                }
                if sent.turns_waited >= PATIENCE && late.is_none() {
                    late = Some(step);
                }
            }
        }
        if self.jobs.is_empty() {
            self.sent.clear();
            return Now::Rest;
        }
        let Some(sent) = self.sent.iter_mut().find(|sent| Some(sent.step) == late) else { return Now::Wait };
        (sent.turns_waited, sent.tries) = (0, sent.tries + 1);
        Now::Send(sent.step)
    }
}

impl Job {
    fn fit(&mut self, stack: &Stack, sort: impl Fn(&Stack) -> Plan) {
        if self.plan.is_of(stack) {
            return;
        }
        if self.goal == Goal::Sorted {
            self.plan.altitudes = sort(stack).altitudes;
        }
        self.plan.altitudes.retain(|&(id, _)| stack.has(id));
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;
    use crate::boxes::{Kind, Side, USUAL_ORDER};
    use crate::stack::tests::boxed;

    const HERE: Tile = Tile { x: 4, y: 5 };
    const THERE: Tile = Tile { x: 6, y: 5 };

    /// A room where the hotel does what it is asked, or not.
    struct Hotel {
        stacks: RefCell<BTreeMap<(i32, i32), Stack>>,
        listens: bool,
    }

    impl Hotel {
        fn new(listens: bool) -> Self {
            let boxes = vec![boxed(1, Kind::Effect, 0, 65), boxed(2, Kind::Condition, 65, 65), boxed(3, Kind::Trigger, 130, 65)];
            let there = vec![boxed(8, Kind::Effect, 0, 65), boxed(9, Kind::Trigger, 65, 65)];
            let stacks = [((4, 5), Stack { boxes, base: 0 }), ((6, 5), Stack { boxes: there, base: 0 })];
            Self { stacks: RefCell::new(stacks.into()), listens }
        }

        fn look(&self, tile: Tile) -> Stack {
            let mut stack = self.stacks.borrow()[&(tile.x, tile.y)].clone();
            stack.boxes.sort_by_key(|boxed| boxed.altitude);
            stack
        }

        fn does(&self, step: Step) {
            let mut stacks = self.stacks.borrow_mut();
            let stack = stacks.values_mut().find(|stack| stack.has(step.id())).expect("its stack");
            let top = stack.boxes.iter().map(|boxed| boxed.altitude + boxed.height).max().unwrap_or(0);
            let boxed = stack.boxes.iter_mut().find(|boxed| boxed.id == step.id()).expect("a box");
            match step {
                Step::Raise(_, altitude) => boxed.altitude = altitude,
                Step::Turn(_, place) => (boxed.direction, boxed.altitude) = (boxed.directions[place], top),
            }
        }

        fn runs(&self, worker: &mut Worker, most: usize) -> Vec<Now> {
            let mut told = Vec::new();
            for _ in 0..most {
                let now = worker.next(|tile| self.look(tile), |stack| stack.sorted(&USUAL_ORDER));
                if let Now::Send(step) = now
                    && self.listens
                {
                    self.does(step);
                }
                told.push(now.clone());
                if now == Now::Rest {
                    break;
                }
            }
            told
        }

        fn numbers(&self, tile: Tile) -> Vec<i32> {
            self.look(tile).boxes.iter().map(|boxed| boxed.id.number).collect()
        }

        fn sort(&self, worker: &mut Worker, tile: Tile) {
            worker.arrange(tile, Goal::Sorted, self.look(tile).sorted(&USUAL_ORDER));
        }
    }

    #[test]
    fn a_stack_is_sorted_with_the_fewest_moves() {
        let (hotel, mut worker) = (Hotel::new(true), Worker::default());
        hotel.sort(&mut worker, HERE);
        assert_eq!(hotel.runs(&mut worker, 9).len(), 3, "two moves, as the one in the middle stays, and the rest");
        assert_eq!((hotel.numbers(HERE), worker.is_busy()), (vec![3, 2, 1], false));
        hotel.sort(&mut worker, HERE);
        assert_eq!(hotel.runs(&mut worker, 9), [Now::Rest]);
    }

    #[test]
    fn the_last_stack_asked_for_goes_first() {
        let (hotel, mut worker) = (Hotel::new(true), Worker::default());
        hotel.sort(&mut worker, HERE);
        hotel.sort(&mut worker, THERE);
        assert_eq!(hotel.runs(&mut worker, 1), [Now::Send(Step::Raise(9.into(), 0))]);
        hotel.runs(&mut worker, 9);
        assert_eq!((hotel.numbers(HERE), hotel.numbers(THERE)), (vec![3, 2, 1], vec![9, 8]));
    }

    #[test]
    fn a_box_that_comes_or_goes_meanwhile_is_counted() {
        let (hotel, mut worker) = (Hotel::new(true), Worker::default());
        hotel.sort(&mut worker, HERE);
        hotel.runs(&mut worker, 1);
        hotel.stacks.borrow_mut().get_mut(&(4, 5)).expect("a stack").boxes.push(boxed(4, Kind::Selector, 195, 100));
        hotel.runs(&mut worker, 9);
        assert_eq!(hotel.numbers(HERE), [3, 4, 2, 1]);
        hotel.sort(&mut worker, THERE);
        hotel.stacks.borrow_mut().get_mut(&(6, 5)).expect("a stack").boxes.clear();
        assert_eq!(hotel.runs(&mut worker, 9), [Now::Rest]);
    }

    #[test]
    fn the_boxes_that_turn_come_back_to_their_height() {
        let (hotel, mut worker) = (Hotel::new(true), Worker::default());
        worker.arrange(HERE, Goal::AsPlanned, hotel.look(HERE).turned(Side::Right));
        hotel.runs(&mut worker, 20);
        let stack = hotel.look(HERE);
        assert!(stack.boxes.iter().all(|boxed| boxed.direction == Direction::East));
        assert_eq!(stack.boxes.iter().map(|boxed| (boxed.id.number, boxed.altitude)).collect::<Vec<_>>(), [(1, 0), (2, 65), (3, 130)]);
    }

    #[test]
    fn the_others_go_on_while_the_hotel_answers_for_one() {
        let (hotel, mut worker) = (Hotel::new(false), Worker::default());
        hotel.sort(&mut worker, HERE);
        hotel.sort(&mut worker, THERE);
        let sent = |now: Now| if let Now::Send(step) = now { step.id().number } else { 0 };
        assert_eq!(hotel.runs(&mut worker, 4).into_iter().map(sent).collect::<Vec<_>>(), [9, 8, 3, 1]);
    }

    #[test]
    fn a_stack_is_left_when_the_hotel_does_not_listen() {
        let (hotel, mut worker) = (Hotel::new(false), Worker::default());
        hotel.sort(&mut worker, THERE);
        let told = hotel.runs(&mut worker, 60);
        let sent = told.iter().filter(|now| matches!(now, Now::Send(_))).count();
        assert_eq!((sent, told.iter().filter(|&now| *now == Now::GiveUp(THERE)).count()), (6, 1));
        assert_eq!((told.last(), worker.is_busy()), (Some(&Now::Rest), false));
    }
}
