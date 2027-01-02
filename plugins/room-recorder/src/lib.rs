use std::collections::VecDeque;

use plugins::prelude::*;

mod allowed;
mod clip;
mod library;
mod pack;
mod scene;
mod screen;
mod tape;
#[cfg(test)]
mod tests;
mod things;
mod wire;

use clip::Clip;
use library::Job;
use scene::{Message, Scene};
use tape::{Player, Tape};
use wire::Writer;

const BEAT: Duration = Duration::from_millis(50);
const AT_ONCE: f64 = 220.0;
const EACH_MILLISECOND: f64 = 0.08;
const MOST_MISSED: usize = 40;
const LONGEST_BEAT: f64 = 500.0;

#[derive(Clone, Copy, Default, PartialEq)]
enum Speed {
    Half,
    #[default]
    Normal,
    Twice,
    Four,
}

impl Speed {
    const fn times(self) -> f64 {
        match self {
            Self::Half => 0.5,
            Self::Normal => 1.0,
            Self::Twice => 2.0,
            Self::Four => 4.0,
        }
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Half => "x0.5",
            Self::Normal => "x1",
            Self::Twice => "x2",
            Self::Four => "x4",
        }
    }

    const fn next(self) -> Self {
        match self {
            Self::Half => Self::Normal,
            Self::Normal => Self::Twice,
            Self::Twice => Self::Four,
            Self::Four => Self::Half,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Choice)]
enum Kept {
    #[label("2 min")]
    Two,
    #[default]
    #[label("5 min")]
    Five,
    #[label("15 min")]
    Fifteen,
}

impl Kept {
    const fn milliseconds(self) -> u32 {
        match self {
            Self::Two => 120_000,
            Self::Five => 300_000,
            Self::Fifteen => 900_000,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq, Choice)]
enum Span {
    #[default]
    #[label("30 s")]
    Short,
    #[label("1 min")]
    Minute,
    #[label("2 min")]
    Long,
    #[label("All")]
    All,
}

impl Span {
    const fn milliseconds(self) -> Option<u32> {
        match self {
            Self::Short => Some(30_000),
            Self::Minute => Some(60_000),
            Self::Long => Some(120_000),
            Self::All => None,
        }
    }
}

#[plugin]
struct Recorder {
    kept: Kept,
    span: Span,
    clips: Vec<Clip>,
    #[skip]
    job: Option<Job>,
    #[skip]
    worker: Timer,
    #[skip]
    watched: Option<u32>,
    #[skip]
    asked_about: Option<u32>,
    #[skip]
    trouble: String,
    #[skip]
    shows_clips: bool,
    #[skip]
    is_typed: bool,
    #[skip]
    live: Scene,
    #[skip]
    tape: Tape,
    #[skip]
    player: Option<Player>,
    #[skip]
    is_paused: bool,
    #[skip]
    speed: Speed,
    #[skip]
    timer: Timer,
    #[skip]
    last: f64,
    #[skip]
    waiting: VecDeque<Message>,
    #[skip]
    allowance: f64,
    #[skip]
    missed: Vec<Message>,
    #[skip]
    is_spectator: bool,
    #[skip]
    unknown: Option<&'static str>,
}

fn now() -> f64 {
    Clock.open_for().as_secs_f64() * 1000.0
}

fn number(id: i32) -> Vec<u8> {
    let mut w = Writer::default();
    w.int(id);
    w.done()
}

const fn is_talk(name: Incoming) -> bool {
    matches!(name, Incoming::Chat | Incoming::Shout | Incoming::Whisper)
}

const fn waits_for_the_return(name: Incoming) -> bool {
    matches!(
        name,
        Incoming::WiredUiShow
            | Incoming::WiredUiHide
            | Incoming::WiredCinematicOperations
            | Incoming::Question
            | Incoming::QuestionAnswered
            | Incoming::QuestionFinished
    )
}

#[events]
impl Events for Recorder {
    #[packets(
        Incoming::OpenConnection,
        Incoming::RoomReady,
        Incoming::CloseConnection,
        Incoming::YouAreSpectator,
        Incoming::YouAreNotSpectator,
        Incoming::RoomProperty,
        Incoming::HeightMap,
        Incoming::HeightMapUpdate,
        Incoming::FloorHeightMap,
        Incoming::RoomVisualizationSettings,
        Incoming::AreaHide,
        Incoming::Objects,
        Incoming::ObjectAdd,
        Incoming::ObjectUpdate,
        Incoming::ObjectRemove,
        Incoming::ObjectRemoveMultiple,
        Incoming::ObjectDataUpdate,
        Incoming::ObjectsDataUpdate,
        Incoming::OneWayDoorStatus,
        Incoming::DiceValue,
        Incoming::FurniRecolorUpdate,
        Incoming::SlideObjectBundle,
        Incoming::WiredMovements,
        Incoming::Items,
        Incoming::ItemAdd,
        Incoming::ItemUpdate,
        Incoming::ItemRemove,
        Incoming::ItemRemoveMultiple,
        Incoming::ItemStateUpdate,
        Incoming::ItemsStateUpdate,
        Incoming::Users,
        Incoming::UserUpdate,
        Incoming::UserRemove,
        Incoming::UserChange,
        Incoming::UserTyping,
        Incoming::Expression,
        Incoming::Sleep,
        Incoming::Dance,
        Incoming::AvatarEffect,
        Incoming::CarryObject,
        Incoming::UseObject,
        Incoming::GamePlayerValue,
        Incoming::FavoriteMembershipUpdate,
        Incoming::PetFigureUpdate,
        Incoming::PetStatusUpdate,
        Incoming::PetLevelUpdate,
        Incoming::PetExperience,
        Incoming::RespectNotification,
        Incoming::Chat,
        Incoming::Shout,
        Incoming::Whisper,
        Incoming::RoomUseHabbicon,
        Incoming::SpecialRoomEffect,
        Incoming::PlaySoundSample,
        Incoming::FurnitureLabelsAndRegions,
        Incoming::FurnitureLabelsAndRegionsUpdate,
        Incoming::WiredFurniTransparency,
        Incoming::WiredFurniHighlight,
        Incoming::WiredFurniVisualizationState,
        Incoming::WiredUserTransparency,
        Incoming::WiredUserHighlight,
        Incoming::WiredUserVisualizationState,
        Incoming::VariableFxConfigs,
        Incoming::VariableFxConfigsRemoved,
        Incoming::VariableFxStatus,
        Incoming::VariableFxStatusRemoved,
        Incoming::WiredUiShow,
        Incoming::WiredUiHide,
        Incoming::WiredCinematicOperations,
        Incoming::Question,
        Incoming::QuestionAnswered,
        Incoming::QuestionFinished
    )]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        let name = packet.name;
        match name {
            Incoming::OpenConnection => return self.leave_replay(),
            Incoming::YouAreSpectator | Incoming::YouAreNotSpectator => {
                self.is_spectator = name == Incoming::YouAreSpectator;
                if self.holds_the_room() {
                    packet.cancel();
                }
                return;
            }
            Incoming::RoomReady | Incoming::CloseConnection => {
                self.leave_replay();
                self.stop_loading();
                self.tape.forget();
                self.is_spectator &= name == Incoming::RoomReady;
            }
            _ if waits_for_the_return(name) => {
                if self.holds_the_room() {
                    self.miss(name, &packet.body);
                    packet.cancel();
                }
                return;
            }
            _ => {}
        }
        self.record(name, &packet.body);
        if self.player.is_some() {
            if is_talk(name) {
                self.miss(name, &packet.body);
            }
            packet.cancel();
        } else if !self.waiting.is_empty() {
            self.waiting.push_back((name, packet.body.clone()));
            packet.cancel();
        }
    }

    fn answered(&mut self, answer: &Answered) {
        self.take_answer(answer);
    }

    fn room_left(&mut self, left: &RoomLeft) {
        self.leave_replay();
        self.stop_loading();
        if left.id == self.live.room {
            self.live = Scene::default();
            self.tape.forget();
        }
    }

    #[packets(Outgoing::OpenFlatConnection, Outgoing::Quit)]
    fn packet_out(&mut self, _: &mut PacketOut) {
        self.leave_replay();
    }
}

impl Recorder {
    fn holds_the_room(&self) -> bool {
        self.player.is_some() || !self.waiting.is_empty()
    }

    fn miss(&mut self, name: Incoming, body: &[u8]) {
        if self.missed.len() >= MOST_MISSED {
            self.missed.remove(0);
        }
        self.missed.push((name, body.to_vec()));
    }

    fn record(&mut self, name: Incoming, body: &[u8]) {
        if self.tape.follow(&mut self.live, now() as u32, name, body, self.kept.milliseconds()).is_none() {
            log!("{} cannot be read, {} bytes", name.name(), body.len());
            self.unknown = Some(name.name());
        }
    }

    fn recorded(&mut self, back: Option<u32>) -> Option<Player> {
        let player = self.tape.recorded(now() as u32, &self.live)?;
        let start = back.map_or(0, |back| player.to.saturating_sub(back));
        Some(player.starting(start))
    }

    fn watch_from(&mut self, back: Option<u32>) {
        if !self.holds_the_room()
            && let Some(player) = self.recorded(back)
        {
            self.show(player, None);
        }
    }

    fn show(&mut self, player: Player, clip: Option<u32>) {
        let shown = self.player.as_ref().map_or(&self.live, |player| &player.shown).clone();
        Self::PANEL.close();
        Chat.clear_screen();
        if self.player.is_none() {
            allowed::held_back().for_each(Outgoing::block);
        }
        self.waiting.push_back((Incoming::YouAreSpectator, number(player.room())));
        (self.player, self.watched) = (Some(player.over(shown)), clip);
        (self.is_paused, self.speed) = (false, Speed::Normal);
        self.begin();
    }

    fn begin(&mut self) {
        self.last = now();
        self.allowance = AT_ONCE;
        self.timer.automate(BEAT, Self::tick);
    }

    fn tick(&mut self) {
        let time = now() - self.last;
        self.last += time;
        self.allowance = (self.allowance + time * EACH_MILLISECOND).min(AT_ONCE);
        if self.waiting.is_empty()
            && let Some(player) = &mut self.player
            && player.is_on_the_way()
        {
            if let Some(changes) = player.come_closer() {
                self.waiting.extend(changes);
                if self.is_paused {
                    self.waiting.extend(player.stand_still());
                }
            }
        } else if self.waiting.is_empty()
            && !self.is_paused
            && let Some(player) = &mut self.player
        {
            let due = player.go_on(time.min(LONGEST_BEAT) * self.speed.times(), (self.allowance / 2.0) as usize);
            self.waiting.extend(due);
            if player.is_over() {
                self.is_paused = true;
                self.waiting.extend(player.stand_still());
            }
        }
        self.deliver();
        if self.player.is_none() && self.waiting.is_empty() {
            self.timer.stop();
        }
    }

    fn deliver(&mut self) {
        while self.allowance >= 1.0
            && let Some((name, body)) = self.waiting.pop_front()
        {
            self.allowance -= 1.0;
            Packets.simulate(name, &body);
            if name == Incoming::RoomReady {
                break;
            }
        }
    }

    fn pause(&mut self, is_paused: bool) {
        let Some(player) = &mut self.player else { return };
        if !is_paused && player.is_over() {
            player.aim(f64::from(player.from));
        }
        self.is_paused = is_paused;
        if is_paused && !player.is_on_the_way() {
            self.waiting.extend(player.stand_still());
        }
    }

    fn jump(&mut self, at: f64) {
        let Some(player) = &mut self.player else { return };
        player.aim(at);
        Chat.clear_screen();
    }

    fn back_to_live(&mut self) {
        let Some(player) = self.player.take() else { return };
        Chat.clear_screen();
        self.watched = None;
        self.waiting.extend(player.shown.turned_into(&self.live));
        if !self.is_spectator {
            self.waiting.push_back((Incoming::YouAreNotSpectator, number(player.room())));
        }
        self.waiting.append(&mut std::mem::take(&mut self.missed).into());
        allowed::held_back().for_each(Outgoing::unblock);
        self.last = now();
        self.deliver();
    }

    fn leave_replay(&mut self) {
        if !self.holds_the_room() {
            return;
        }
        let room = self.player.as_ref().map_or(self.live.room, Player::room);
        if self.player.take().is_some() {
            allowed::held_back().for_each(Outgoing::unblock);
        }
        self.watched = None;
        self.timer.stop();
        self.waiting.clear();
        self.missed.clear();
        if !self.is_spectator {
            Packets.simulate(Incoming::YouAreNotSpectator, &number(room));
        }
    }
}
