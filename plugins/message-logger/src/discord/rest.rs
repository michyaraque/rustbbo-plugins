use std::collections::{BTreeMap, BTreeSet, VecDeque};

use plugins::prelude::*;

use super::api::signed;

const TAG: &str = "bot:";
const MOST_FLYING: usize = 3;
const MOST_WAITING: usize = 500;
const TOO_MANY_REQUESTS: u16 = 429;
const FIRST_WAIT_MS: u64 = 1_000;
const LONGEST_WAIT_MS: u64 = 60_000;

pub struct Rest<J> {
    waiting: VecDeque<(J, Request)>,
    flying: BTreeMap<u32, (J, Request)>,
    stale: BTreeSet<u32>,
    next: u32,
    held_until: u64,
    pub dropped: usize,
}

impl<J> Default for Rest<J> {
    fn default() -> Self {
        Self { waiting: VecDeque::new(), flying: BTreeMap::new(), stale: BTreeSet::new(), next: 0, held_until: 0, dropped: 0 }
    }
}

fn wait_of(reply: &WebReply) -> u64 {
    let seconds =
        reply.header("Retry-After").and_then(|value| value.trim().parse::<f64>().ok()).filter(|wait| wait.is_finite() && *wait >= 0.0);
    seconds.map_or(FIRST_WAIT_MS, |seconds| (seconds * 1_000.0).ceil() as u64).clamp(FIRST_WAIT_MS, LONGEST_WAIT_MS)
}

pub fn is_ours(reply: &WebReply) -> bool {
    reply.tag.starts_with(TAG)
}

impl<J> Rest<J> {
    pub fn push(&mut self, job: J, request: Request) -> Option<J> {
        let dropped = (self.waiting.len() >= MOST_WAITING).then(|| self.waiting.pop_front()).flatten().map(|(job, _)| job);
        self.dropped += usize::from(dropped.is_some());
        self.waiting.push_back((job, request));
        dropped
    }

    pub fn clear(&mut self) {
        self.waiting.clear();
        self.stale.extend(self.flying.keys().copied());
        self.flying.clear();
    }

    pub fn is_idle(&self) -> bool {
        self.waiting.is_empty() && self.flying.is_empty()
    }

    pub fn waits_for(&self, is_it: impl Fn(&J) -> bool) -> bool {
        self.waiting.iter().chain(self.flying.values()).any(|(job, _)| is_it(job))
    }

    pub fn send(&mut self, now: u64, token: &str) {
        while now >= self.held_until && self.flying.len() + self.stale.len() < MOST_FLYING {
            let Some((job, request)) = self.waiting.pop_front() else { return };
            self.next = self.next.wrapping_add(1);
            Web.request(&signed(request.clone(), token).tag(format!("{TAG}{}", self.next)));
            self.flying.insert(self.next, (job, request));
        }
    }

    pub fn heard(&mut self, reply: &WebReply, now: u64) -> Option<J> {
        let number = reply.tag.strip_prefix(TAG)?.parse::<u32>().ok()?;
        if self.stale.remove(&number) {
            return None;
        }
        let (job, request) = self.flying.remove(&number)?;
        if reply.status == TOO_MANY_REQUESTS {
            self.held_until = self.held_until.max(now + wait_of(reply));
            self.waiting.push_front((job, request));
            return None;
        }
        Some(job)
    }
}
