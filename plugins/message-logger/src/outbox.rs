use std::collections::VecDeque;

use plugins::prelude::*;

use crate::entry::{Entry, Kind};
use crate::message::{MOST_EMBEDS, Message, lines_together, one_embed_each};

pub const MOST_WAITING: usize = 2_000;
pub const PAUSE_BETWEEN_SENDS_MS: u64 = 2_500;
pub const FIRST_RETRY_MS: u64 = 5_000;
pub const TAG: &str = "outbox";
pub const PARTING_TAG: &str = "outbox of the avatar before";
const LONGEST_RETRY_MS: u64 = 60_000;
const LONGEST_ANSWER_WAIT_MS: u64 = 45_000;
const MOST_FAILED_TRIES: u32 = 5;
const TOO_MANY_REQUESTS: u16 = 429;
const NOTHING_ANSWERED: u16 = 0;
const SERVER_ERRORS: u16 = 500;

pub fn has_test(entries: &[Entry]) -> bool {
    entries.iter().any(|entry| entry.kind == Kind::Test)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Delivered { entries: Vec<Entry> },
    Rejected { code: u16, entries: Vec<Entry> },
    Retrying,
    GaveUp { entries: Vec<Entry> },
}

struct Sending {
    entries: Vec<Entry>,
    since: u64,
}

#[derive(Default)]
pub struct Outbox {
    waiting: VecDeque<Entry>,
    sending: Option<Sending>,
    next_send_at: u64,
    retry_wait: u64,
    failed_tries: u32,
    pub sent: usize,
    pub skipped: usize,
}

fn told_wait_ms(reply: &WebReply) -> Option<u64> {
    let seconds = reply.header("Retry-After")?.trim().parse::<f64>().ok().filter(|wait| wait.is_finite() && *wait >= 0.0)?;
    Some(((seconds * 1_000.0).ceil() as u64).min(LONGEST_RETRY_MS))
}

impl Outbox {
    pub fn push(&mut self, entry: Entry) {
        if self.waiting.len() >= MOST_WAITING {
            self.waiting.pop_front();
            self.skipped += 1;
        }
        self.waiting.push_back(entry);
    }

    fn put_back(&mut self, entries: Vec<Entry>) {
        for entry in entries.into_iter().rev() {
            self.waiting.push_front(entry);
        }
    }

    pub fn clear(&mut self) {
        self.waiting.clear();
        self.sending = None;
    }

    pub fn waiting(&self) -> usize {
        self.waiting.len() + self.sending.as_ref().map_or(0, |sending| sending.entries.len())
    }

    pub fn is_idle(&self) -> bool {
        self.waiting.is_empty() && self.sending.is_none()
    }

    pub fn is_waiting_for(&self, reply: &WebReply, tag: &str) -> bool {
        self.sending.is_some() && reply.tag == tag
    }

    pub fn stop_waiting_for_silence(&mut self, now: u64) -> Option<Outcome> {
        let late = self.sending.take_if(|sending| now >= sending.since + LONGEST_ANSWER_WAIT_MS)?;
        Some(self.retry_after_failure(now, late))
    }

    pub fn is_ready(&self, now: u64) -> bool {
        self.sending.is_none() && !self.waiting.is_empty() && now >= self.next_send_at
    }

    pub fn send(&mut self, now: u64, imager: &str, me: &str) -> Message {
        let entries = self.waiting.make_contiguous();
        let (embeds, taken) = if entries.len() <= MOST_EMBEDS {
            let embeds = one_embed_each(entries, imager);
            let taken = embeds.len();
            (embeds, taken)
        } else {
            lines_together(entries)
        };
        let entries: Vec<Entry> = self.waiting.drain(..taken).collect();
        let is_mine = entries.iter().all(|entry| entry.who.eq_ignore_ascii_case(me));
        self.sending = Some(Sending { entries, since: now });
        Message::of(embeds, is_mine)
    }

    pub fn answered(&mut self, now: u64, reply: &WebReply) -> Outcome {
        let Some(sending) = self.sending.take() else {
            return Outcome::Retrying;
        };
        if reply.is_fine() {
            self.failed_tries = 0;
            self.retry_wait = 0;
            self.next_send_at = now + PAUSE_BETWEEN_SENDS_MS;
            self.sent += sending.entries.len();
            return Outcome::Delivered { entries: sending.entries };
        }
        match reply.status {
            TOO_MANY_REQUESTS => {
                match told_wait_ms(reply) {
                    Some(wait) => self.next_send_at = now + wait,
                    None => self.wait_longer(now),
                }
                self.put_back(sending.entries);
                Outcome::Retrying
            }
            NOTHING_ANSWERED => self.retry_after_failure(now, sending),
            code if code >= SERVER_ERRORS => self.retry_after_failure(now, sending),
            code => {
                self.next_send_at = now + PAUSE_BETWEEN_SENDS_MS;
                Outcome::Rejected { code, entries: sending.entries }
            }
        }
    }

    fn wait_longer(&mut self, now: u64) {
        self.retry_wait = (self.retry_wait * 2).clamp(FIRST_RETRY_MS, LONGEST_RETRY_MS);
        self.next_send_at = now + self.retry_wait;
    }

    fn retry_after_failure(&mut self, now: u64, sending: Sending) -> Outcome {
        self.wait_longer(now);
        self.failed_tries += 1;
        if self.failed_tries >= MOST_FAILED_TRIES {
            self.failed_tries = 0;
            self.skipped += sending.entries.len();
            return Outcome::GaveUp { entries: sending.entries };
        }
        self.put_back(sending.entries);
        Outcome::Retrying
    }
}
