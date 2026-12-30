use std::collections::{BTreeMap, BTreeSet, VecDeque};

use plugins::prelude::*;

use super::api::signed;

const TAG: &str = "bot:";
const MOST_FLYING: usize = 3;
const MOST_WAITING: usize = 500;
const MOST_TRIES: u8 = 4;
const TOO_MANY_REQUESTS: u16 = 429;
const NOTHING_ANSWERED: u16 = 0;
const SERVER_ERRORS: u16 = 500;
const FIRST_WAIT_MS: u64 = 1_000;
const LONGEST_WAIT_MS: u64 = 60_000;

struct Errand<J> {
    job: J,
    request: Request,
    tries: u8,
}

pub struct Rest<J> {
    waiting: VecDeque<Errand<J>>,
    flying: BTreeMap<u32, Errand<J>>,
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

fn is_passing(reply: &WebReply) -> bool {
    reply.status == NOTHING_ANSWERED || reply.status >= SERVER_ERRORS
}

pub fn is_ours(reply: &WebReply) -> bool {
    reply.tag.starts_with(TAG)
}

impl<J> Rest<J> {
    pub fn push(&mut self, job: J, request: Request) -> Option<J> {
        let dropped = (self.waiting.len() >= MOST_WAITING).then(|| self.waiting.pop_front()).flatten().map(|errand| errand.job);
        self.dropped += usize::from(dropped.is_some());
        self.waiting.push_back(Errand { job, request, tries: 0 });
        dropped
    }

    pub fn push_first(&mut self, job: J, request: Request) -> Option<J> {
        let dropped = (self.waiting.len() >= MOST_WAITING).then(|| self.waiting.pop_back()).flatten().map(|errand| errand.job);
        self.dropped += usize::from(dropped.is_some());
        self.waiting.push_front(Errand { job, request, tries: 0 });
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
        self.waiting.iter().chain(self.flying.values()).any(|errand| is_it(&errand.job))
    }

    pub fn send(&mut self, now: u64, token: &str) {
        while now >= self.held_until && self.flying.len() + self.stale.len() < MOST_FLYING {
            let Some(errand) = self.waiting.pop_front() else { return };
            self.next = self.next.wrapping_add(1);
            Web.request(&signed(errand.request.clone(), token).tag(format!("{TAG}{}", self.next)));
            self.flying.insert(self.next, errand);
        }
    }

    pub fn heard(&mut self, reply: &WebReply, now: u64) -> Option<J> {
        let number = reply.tag.strip_prefix(TAG)?.parse::<u32>().ok()?;
        if self.stale.remove(&number) {
            return None;
        }
        let mut errand = self.flying.remove(&number)?;
        if reply.status == TOO_MANY_REQUESTS {
            self.held_until = self.held_until.max(now + wait_of(reply));
            self.waiting.push_front(errand);
            return None;
        }
        if is_passing(reply) && errand.tries + 1 < MOST_TRIES {
            errand.tries += 1;
            self.held_until = self.held_until.max(now + (FIRST_WAIT_MS << errand.tries));
            self.waiting.push_front(errand);
            return None;
        }
        Some(errand.job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(status: u16, tag: &str) -> WebReply {
        WebReply { status, tag: tag.to_owned(), ..WebReply::default() }
    }

    #[test]
    fn a_request_that_got_no_answer_goes_again_a_few_times_and_then_gives_up() {
        let _client = plugins::testing::Client::with(crate::MessageLogger::default());
        let mut rest: Rest<&str> = Rest::default();
        rest.push("post", Request::post("https://discord.com/api/v10/channels/1/messages"));
        let mut now = 0;
        for number in 1..MOST_TRIES as u32 {
            rest.send(now, "t");
            assert_eq!(rest.heard(&answer(503, &format!("{TAG}{number}")), now), None, "try {number} is kept");
            now = rest.held_until;
        }
        rest.send(now, "t");
        assert_eq!(rest.heard(&answer(0, &format!("{TAG}{}", MOST_TRIES)), now), Some("post"), "the last one is told");
        rest.push("read", Request::get("https://discord.com/api/v10/channels/1/messages"));
        rest.send(now, "t");
        assert_eq!(rest.heard(&answer(404, &format!("{TAG}{}", MOST_TRIES + 1)), now), Some("read"), "a refusal is told at once");
    }

    #[test]
    fn reading_what_was_written_in_discord_goes_before_everything_waiting() {
        let _client = plugins::testing::Client::with(crate::MessageLogger::default());
        let mut rest: Rest<&str> = Rest::default();
        for _ in 0..10 {
            rest.push("post", Request::post("https://discord.com/api/v10/channels/1/messages"));
        }
        rest.push_first("read", Request::get("https://discord.com/api/v10/channels/2/messages"));
        rest.send(0, "t");
        assert_eq!(rest.heard(&answer(200, &format!("{TAG}1")), 0), Some("read"));
    }
}
