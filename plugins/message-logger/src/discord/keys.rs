use plugins::prelude::*;

const FILE: &str = "discord.json";
const HOSTS: [&str; 4] = ["discord.com", "canary.discord.com", "ptb.discord.com", "discordapp.com"];
const SCHEME: &str = "https://";
const WEBHOOKS: &str = "/api/webhooks/";
const PREFIX: &str = "Bot ";
const LONGEST: usize = 300;

#[saved]
pub struct Keys {
    pub webhook: String,
    pub token: String,
}

impl Keys {
    pub fn load() -> Self {
        Storage.load(FILE).unwrap_or_default()
    }

    pub fn save(&self) {
        if *self == Self::default() {
            Storage.delete(FILE);
        } else {
            Storage.save(FILE, self);
        }
    }
}

fn is_plain(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST && text.bytes().all(|byte| byte.is_ascii_graphic())
}

pub fn webhook_of(written: &str) -> Option<String> {
    let address = written.trim();
    let rest = address.strip_prefix(SCHEME)?;
    let host = rest.split(['/', '?', '#']).next()?;
    let is_hook = rest[host.len()..].strip_prefix(WEBHOOKS).is_some_and(|hook| hook.contains('/'));
    (HOSTS.contains(&host) && is_hook && is_plain(address)).then(|| address.to_owned())
}

pub fn token_of(written: &str) -> Option<String> {
    let token = written.trim();
    let token = token.strip_prefix(PREFIX).unwrap_or(token).trim();
    is_plain(token).then(|| token.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_address_of_a_discord_webhook_is_kept() {
        let hook = "https://discord.com/api/webhooks/111/abc-DEF_9";
        assert_eq!(webhook_of(&format!("  {hook} ")).as_deref(), Some(hook));
        for kept in ["https://ptb.discord.com/api/webhooks/1/a", "https://discordapp.com/api/webhooks/1/a?thread_id=5"] {
            assert!(webhook_of(kept).is_some(), "{kept}");
        }
        for wrong in [
            "http://discord.com/api/webhooks/1/a",
            "https://discord.com.evil.test/api/webhooks/1/a",
            "https://evil.test/api/webhooks/1/a",
            "https://discord.com/api/webhooks/1",
            "https://discord.com/channels/1/2",
            "https://discord.com/api/webhooks/1/a b",
            "",
        ] {
            assert_eq!(webhook_of(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_token_is_kept_without_its_prefix_or_spaces() {
        assert_eq!(token_of(" Bot MTA.xyz-_9 ").as_deref(), Some("MTA.xyz-_9"));
        assert_eq!(token_of("MTA.xyz").as_deref(), Some("MTA.xyz"));
        assert_eq!((token_of(""), token_of("two words"), token_of("a\nb")), (None, None, None));
    }
}
