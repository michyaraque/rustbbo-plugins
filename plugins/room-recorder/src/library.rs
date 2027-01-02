use plugins::prelude::*;

use crate::clip::{Clip, Loader, Saver, Step};
use crate::{BEAT, Recorder};

const ROOM_FOR_CLIPS: u32 = 8 << 20;
const HEAVIEST: usize = 5 << 20;
const SHORTEST: u32 = 1_000;
const LONGEST_NAME: usize = 40;
const RENAME: &str = "New name of the clip";

pub enum Job {
    Save { saver: Box<Saver>, clip: Clip },
    Load { loader: Box<Loader>, id: u32 },
}

impl Job {
    pub fn part(&self) -> f32 {
        match self {
            Self::Save { saver, .. } => saver.part(),
            Self::Load { loader, .. } => loader.part(),
        }
    }
}

fn written(date: Date) -> String {
    format!("{}-{:02}-{:02} {:02}:{:02}", date.year, date.month, date.day, date.hour, date.minute)
}

impl Recorder {
    fn taken(&self) -> u32 {
        self.clips.iter().map(|clip| clip.bytes).sum()
    }

    pub fn space_used(&self) -> u32 {
        (self.taken() * 100).div_ceil(ROOM_FOR_CLIPS)
    }

    pub fn keep(&mut self, back: Option<u32>, is_typed: bool) {
        if self.job.is_some() || self.watched.is_some() {
            return;
        }
        self.is_typed = is_typed;
        self.trouble.clear();
        let Some(player) = self.player.clone().or_else(|| self.recorded(back)) else {
            return self.complain("There is nothing to keep yet.");
        };
        let length = player.to - player.start;
        if length < SHORTEST {
            return self.complain("Wait a second: there is nothing to keep yet.");
        }
        let saver = Saver::new(player);
        if saver.weight() > HEAVIEST {
            return self.complain("Too much happens in this room. Keep a shorter clip.");
        }
        self.job = Some(Job::Save { saver: Box::new(saver), clip: self.named(length) });
        self.worker.automate(BEAT, Self::work);
    }

    fn named(&self, length: u32) -> Clip {
        let id = self.clips.iter().map(|clip| clip.id).max().unwrap_or_default() + 1;
        let room = Room.info().map(|room| room.name).unwrap_or_default();
        let usual = if room.is_empty() { format!("Clip {id}") } else { room.clone() };
        let mut name = usual.clone();
        for number in 2.. {
            if self.clips.iter().all(|clip| clip.name != name) {
                break;
            }
            name = format!("{usual} ({number})");
        }
        Clip { id, name, room, hotel: Hotel.name(), when: written(Clock.now()), length, bytes: 0 }
    }

    pub fn play(&mut self, id: u32) {
        let here = Hotel.name();
        let Some(clip) = self.clips.iter().find(|clip| clip.id == id && clip.hotel == here) else { return };
        if matches!(self.job, Some(Job::Save { .. })) {
            return;
        }
        self.trouble.clear();
        let loader = Storage.read_bytes(clip.file()).and_then(|file| Loader::new(file, &self.live));
        let Some(loader) = loader else { return self.is_broken() };
        self.job = Some(Job::Load { loader: Box::new(loader), id });
        self.worker.automate(BEAT, Self::work);
    }

    fn is_broken(&mut self) {
        self.complain("This clip can no longer be read.");
    }

    fn complain(&mut self, trouble: &str) {
        self.trouble = trouble.into();
        self.tell(trouble);
    }

    fn tell(&mut self, text: &str) {
        if std::mem::take(&mut self.is_typed) {
            Chat.notice(text);
        }
    }

    pub fn stop_loading(&mut self) {
        self.job.take_if(|job| matches!(job, Job::Load { .. }));
    }

    fn work(&mut self) {
        match self.job.take() {
            Some(Job::Save { mut saver, clip }) => match saver.go_on() {
                Some(file) => self.put_away(clip, &file),
                None => self.job = Some(Job::Save { saver, clip }),
            },
            Some(Job::Load { loader, id }) if self.player.is_none() && self.holds_the_room() => self.job = Some(Job::Load { loader, id }),
            Some(Job::Load { mut loader, id }) => match loader.go_on() {
                Step::More => self.job = Some(Job::Load { loader, id }),
                Step::Done(player) => self.show(*player, Some(id)),
                Step::Broken => self.is_broken(),
            },
            None => {}
        }
        if self.job.is_none() {
            self.worker.stop();
        }
    }

    fn put_away(&mut self, clip: Clip, file: &[u8]) {
        if self.taken() + file.len() as u32 > ROOM_FOR_CLIPS || !Storage.write_bytes(clip.file(), file) {
            return self.complain("There is no space left. Delete an old clip first.");
        }
        self.tell(&format!("Clip kept: {}", clip.name));
        self.clips.insert(0, Clip { bytes: file.len() as u32, ..clip });
        self.shows_clips = true;
    }

    pub fn ask_name(&mut self, clip: &Clip) {
        self.asked_about = Some(clip.id);
        Windows.ask(RENAME, &clip.name);
    }

    pub fn take_answer(&mut self, answer: &Answered) {
        let id = self.asked_about.take_if(|_| answer.question == RENAME);
        let name: String = answer.text.trim().chars().take(LONGEST_NAME).collect();
        let clip = self.clips.iter_mut().find(|clip| answer.is_yes && !name.is_empty() && Some(clip.id) == id);
        if let Some(clip) = clip {
            clip.name = name;
        }
    }

    pub fn forget(&mut self, id: u32) {
        if self.watched == Some(id) {
            self.back_to_live();
        }
        for clip in self.clips.extract_if(.., |clip| clip.id == id) {
            Storage.delete(clip.file());
        }
    }
}
