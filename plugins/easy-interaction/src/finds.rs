use std::ops::Range;

const SCHEMES: [&str; 2] = ["https://", "http://"];
const PAGE: &str = "www.";
const AROUND: [char; 10] = ['(', '[', '{', '<', '"', '\'', '«', '“', '¡', '¿'];
const AFTER: [char; 15] = ['.', ',', ';', ':', '!', '?', ')', ']', '}', '>', '"', '\'', '»', '”', '…'];
/// How the name of a page ends when nothing else says that it is one, so that `hello.but` is not taken for a page.
const ENDINGS: [&str; 45] = [
    "app", "ar", "be", "biz", "blog", "br", "cat", "cc", "ch", "cl", "club", "co", "com", "de", "dev", "es", "eu", "fi", "fr", "games",
    "gg", "info", "io", "it", "link", "live", "me", "mx", "net", "news", "nl", "online", "org", "pe", "pt", "shop", "site", "store", "tr",
    "tv", "uk", "us", "uy", "ve", "xyz",
];
const SHORTEST_COMMAND: usize = 2;
const FACES: [&str; 1] = ["xd"];

fn inside(word: &str) -> usize {
    word.len() - word.trim_start_matches(AROUND).len()
}

const PAIRS: [(char, char); 7] = [('"', '"'), ('\'', '\''), ('(', ')'), ('[', ']'), ('«', '»'), ('“', '”'), ('‘', '’')];
const ROOM: &str = ":roomid";

/// Where the commands of a text are. Between quotes or brackets a command takes all its words: `:color red` in `say ":color red"`.
pub fn commands(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for word in text.split_whitespace() {
        let at = word.as_ptr() as usize - text.as_ptr() as usize;
        let Some(command) = command(word).map(|part| at + part.start..at + part.end) else { continue };
        if found.last().is_some_and(|last| last.end > command.start) {
            continue;
        }
        let end = closed(text, &command).or_else(|| numbered(text, &command)).unwrap_or(command.end);
        found.push(command.start..end);
    }
    found
}

fn closed(text: &str, command: &Range<usize>) -> Option<usize> {
    let opening = text[..command.start].chars().next_back()?;
    let (_, closing) = PAIRS.into_iter().find(|(opens, _)| *opens == opening)?;
    let line = text[command.end..].split(['\r', '\n']).next()?;
    let words = &line[..line.find(closing)?];
    Some(command.end + words.trim_end().len())
}

/// A room is always said with its number.
fn numbered(text: &str, command: &Range<usize>) -> Option<usize> {
    if !text[command.clone()].eq_ignore_ascii_case(ROOM) {
        return None;
    }
    let number = text[command.end..].strip_prefix(' ')?;
    let digits = number.bytes().take_while(u8::is_ascii_digit).count();
    (digits > 0).then_some(command.end + 1 + digits)
}

/// Where the command of a word is: `:life` in `(:life)`. A face such as `:D` or `:DDD` is not one.
fn command(word: &str) -> Option<Range<usize>> {
    let start = inside(word);
    let name = word[start..].strip_prefix(':')?;
    let name = &name[..name.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '-')).unwrap_or(name.len())];
    let first = name.chars().next().filter(|c| c.is_alphabetic())?;
    let is_face = name.chars().all(|c| c == first) || FACES.contains(&name.to_lowercase().as_str());
    (name.chars().count() >= SHORTEST_COMMAND && !is_face).then(|| start..start + 1 + name.len())
}

fn scheme(text: &str) -> usize {
    let is_it = |scheme: &str| text.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme));
    SCHEMES.into_iter().find(|scheme| is_it(scheme)).map_or(0, str::len)
}

fn host(text: &str) -> &str {
    &text[..text.find(['/', '?', '#']).unwrap_or(text.len())]
}

fn is_host(host: &str) -> bool {
    let is_label = |label: &str| !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let ends_like_a_name = host.rsplit('.').next().is_some_and(|last| last.len() > 1 && last.bytes().all(|b| b.is_ascii_alphabetic()));
    host.contains('.') && host.split('.').all(is_label) && ends_like_a_name
}

fn has_known_ending(host: &str) -> bool {
    host.rsplit('.').next().is_some_and(|last| ENDINGS.contains(&last.to_lowercase().as_str()))
}

/// Where the link of a word is: `https://example.com`, `www.example.com`, `example.com` or `example.any/a`.
pub fn link(word: &str) -> Option<Range<usize>> {
    let start = inside(word);
    let text = &word[start..];
    let is_part = |c: char| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}');
    let text = text[..text.find(|c| !is_part(c)).unwrap_or(text.len())].trim_end_matches(AFTER);
    let scheme = scheme(text);
    let (rest, host) = (&text[scheme..], host(&text[scheme..]));
    let is_page = host.get(..PAGE.len()).is_some_and(|start| start.eq_ignore_ascii_case(PAGE));
    let has_path = rest.len() > host.len() + 1;
    (is_host(host) && (scheme > 0 || is_page || has_path || has_known_ending(host))).then(|| start..start + text.len())
}

/// The whole address of a link that `link` has found.
pub fn address(link: &str) -> String {
    let start = scheme(link);
    let (scheme, rest) = link.split_at(start);
    let host = host(rest);
    let scheme = if scheme.is_empty() { SCHEMES[0].to_owned() } else { scheme.to_lowercase() };
    format!("{scheme}{}{}", host.to_lowercase(), &rest[host.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(find: impl Fn(&str) -> Option<Range<usize>>, word: &str) -> Option<&str> {
        find(word).map(|part| &word[part])
    }

    #[test]
    fn commands_are_told_apart_from_faces_and_hours() {
        for (word, command) in
            [(":life", ":life"), ("(:vida),", ":vida"), (":sí!", ":sí"), (":top10", ":top10"), ("«:give-all»", ":give-all")]
        {
            assert_eq!(found(super::command, word), Some(command));
        }
        for word in [":", ":)", ":D", ":DDD", ":ooo", ":xD", "xD", "10:30", "hi:you", "::", ":3"] {
            assert_eq!(found(super::command, word), None, "{word}");
        }
    }

    #[test]
    fn a_command_between_quotes_takes_all_its_words() {
        let found = |text: &'static str| commands(text).into_iter().map(|part| &text[part]).collect::<Vec<_>>();
        assert_eq!(found("say \":color dark red\" or (:sign 7 )"), [":color dark red", ":sign 7"]);
        assert_eq!(found("say :color red and :life"), [":color", ":life"]);
        assert_eq!(found("it is \":color red\rin another line\""), [":color"]);
        assert_eq!(found("come :roomid 1234, or :roomid"), [":roomid 1234", ":roomid"]);
        assert_eq!(found("(:life :top)"), [":life :top"]);
    }

    #[test]
    fn links_lose_what_is_around_them() {
        for (word, link) in [
            ("https://example.com", "https://example.com"),
            ("(http://example.com/a?b=c),", "http://example.com/a?b=c"),
            ("www.example.com.", "www.example.com"),
            ("Example.com/Room", "Example.com/Room"),
            ("example.com!", "example.com"),
            ("my-page.example.es", "my-page.example.es"),
            ("example.any/a", "example.any/a"),
        ] {
            assert_eq!(found(super::link, word), Some(link));
        }
        for word in
            ["hello.but", "1.50", ".com", "1.5/2", "and/or", "www.", "https://", "etc.../b", "ftp://example.com/a", "pip@example.com"]
        {
            assert_eq!(found(super::link, word), None, "{word}");
        }
    }

    #[test]
    fn an_address_is_whole() {
        assert_eq!(address("Example.com/Room"), "https://example.com/Room");
        assert_eq!(address("HTTP://Example.com"), "http://example.com");
    }
}
