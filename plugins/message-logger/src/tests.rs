use plugins::testing::Client;

use super::*;
use crate::entry::escaped;
use crate::groups::{Block, blocks};
use crate::journal::CHUNK;
use crate::message::lines_together;
use crate::outbox::MOST_WAITING;
use crate::query::Query;
use crate::time::{LocalTime, date_of, day_of_text, days_in_month, days_since_1970, iso, weekday_from_monday};

const HOOK: &str = "https://discord.com/api/webhooks/111/test-token";
const TOKEN: &str = "MTA.test-token";
const FIGURE: &str = "hd-180-1.ch-210-66.lg-270-82";
const API: &str = "https://discord.com/api/v10";
const OWNER: &str = "7";

fn connected() -> MessageLogger {
    MessageLogger { method: Method::Webhook, has_seen_discord: true, ..MessageLogger::default() }
}

fn with_webhook(logger: MessageLogger) -> Client<MessageLogger> {
    let mut client = Client::with(logger);
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord").click("Use a webhook").click("Next").write("Webhook address", HOOK).click("Connect the webhook");
    client.wait(Duration::from_secs(1));
    client.page_replies_json(HOOK, 204, "");
    client.wait(Duration::from_secs(3));
    client
}

fn with_token(client: &mut Client<MessageLogger>, token: &str) {
    client.open(MessageLogger::PANEL).tab("Discord").write("Token of the bot", token).click("Connect the bot");
}

fn only_logs() -> MessageLogger {
    MessageLogger { route: Route::OnlyLogs, has_seen_discord: true, ..MessageLogger::default() }
}

fn unescaped(written: &str) -> String {
    let mut plain = String::with_capacity(written.len());
    let mut letters = written.chars();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            plain.push(letter);
            continue;
        }
        match letters.next() {
            Some('n') => plain.push('\n'),
            Some('t') => plain.push('\t'),
            Some(other) => plain.push(other),
            None => plain.push('\\'),
        }
    }
    plain
}

fn bodies_tagged(client: &Client<MessageLogger>, tag: &str, address: &str) -> Vec<String> {
    let tagged = format!("tag: \"{tag}");
    let addressed = format!("address: \"{address}\"");
    client
        .done()
        .iter()
        .filter(|done| done.starts_with("Web.request(") && done.contains(&tagged) && done.contains(&addressed))
        .filter_map(|done| {
            let start = done.find("Json(\"")? + "Json(\"".len();
            let end = done.rfind("\")), tag: ")?;
            Some(unescaped(&done[start..end]))
        })
        .collect()
}

fn posts(client: &Client<MessageLogger>) -> Vec<String> {
    bodies_tagged(client, outbox::TAG, HOOK).into_iter().filter(|body| !body.contains("It works.")).collect()
}

fn asked(client: &Client<MessageLogger>, address: &str) -> usize {
    let addressed = format!("address: \"{address}\"");
    client.done().iter().filter(|done| done.starts_with("Web.request(") && done.contains(&addressed)).count()
}

fn pip_with_a_look(client: &mut Client<MessageLogger>) {
    client.is_here(User { name: "Pip".to_owned(), look: Look::new(FIGURE, Gender::Female), ..User::default() });
}

fn lines_kept(client: &Client<MessageLogger>) -> usize {
    client.plugin().journal.lines()
}

fn waits(status: u16, seconds: &str) -> WebReply {
    WebReply { status, headers: vec![("retry-after".to_owned(), seconds.to_owned())], ..WebReply::default() }
}

const TODAY_AT_NOON: i64 = 1_906_718_400;
const TODAY: Date = Date { year: 2030, month: 6, day: 3, weekday: Weekday::Monday, hour: 12, minute: 0, second: 0 };

fn at_today(client: &mut Client<MessageLogger>) {
    client.when(|| Clock.seconds(), TODAY_AT_NOON);
    client.when(|| Clock.now(), TODAY);
}

#[test]
fn the_pretend_clock_is_the_one_the_tests_expect() {
    assert_eq!(iso(TODAY_AT_NOON), "2030-06-03T12:00:00Z");
}

#[test]
fn the_discord_tab_walks_through_the_setup_the_first_time() {
    let mut client = Client::with(MessageLogger::default());
    assert!(client.is_open(MessageLogger::PANEL));
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord");
    assert!(window.shows("Step 1 / 3") && window.shows("How should it reach Discord?"));
    window.click("Use a webhook");
    assert!(window.shows("5. Press Copy Webhook URL."));
    window.click("Next");
    assert!(!window.is_enabled("Connect the webhook"));
    window.write("Webhook address", "https://discord.com/channels/1/2");
    assert!(window.shows("This is not the address of a webhook") && !window.is_enabled("Connect the webhook"));
    window.write("Webhook address", HOOK).click("Connect the webhook");
    client.wait(Duration::from_secs(1));
    client.page_replies_json(HOOK, 204, "");
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord");
    assert!(window.shows("Discord received it: look at your channel."), "the test goes by itself");
    assert!(window.shows("Connected") && window.shows("Change the webhook"));
    client.says("Pip", "logged at once");
    client.wait(Duration::from_secs(3));
    assert!(posts(&client).concat().contains("logged at once"));
    client.restart();
    assert!(!client.is_open(MessageLogger::PANEL));
}

#[test]
fn a_webhook_kept_in_the_settings_by_an_older_version_moves_to_the_file_of_the_plugin() {
    let mut client = Client::with(MessageLogger { webhook: HOOK.to_owned(), has_seen_discord: true, ..MessageLogger::default() });
    assert!(client.plugin().webhook.is_empty() && client.plugin().method == Method::Webhook);
    assert!(client.open(MessageLogger::PANEL).tab("Discord").shows("Connected"));
    client.restart();
    assert!(client.plugin().webhook.is_empty() && client.open(MessageLogger::PANEL).tab("Discord").shows("Connected"));
    client.says("Pip", "hello");
    client.wait(Duration::from_secs(1));
    assert_eq!(posts(&client).len(), 1, "it goes on sending to it");
}

#[test]
fn the_discord_tab_can_turn_discord_off() {
    let mut client = Client::with(MessageLogger::default());
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord").click("Do not send to Discord, only keep Logs");
    assert_eq!(client.plugin().route, Route::OnlyLogs);
    assert!(client.open(MessageLogger::PANEL).tab("Discord").shows("Discord is off: messages are only kept in Logs."));
}

#[test]
fn a_connected_webhook_can_be_tested_changed_and_disconnected() {
    let mut client = with_webhook(connected());
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord").click("Send a test");
    client.wait(Duration::from_secs(1));
    client.page_replies_json(HOOK, 404, r#"{"message": "Unknown Webhook", "code": 10015}"#);
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord");
    assert!(window.shows("The webhook was deleted or its address is wrong: copy it again from Discord."));
    window.click("Change the webhook");
    assert!(window.shows("Paste the webhook") && window.shows("A webhook is saved. Paste another one to change it."));
    let mut client = with_webhook(connected());
    client.open(MessageLogger::PANEL).tab("Discord").click("Disconnect");
    client.say_yes();
    assert!(client.open(MessageLogger::PANEL).tab("Discord").shows("Step 1 / 3"));
    client.restart();
    assert!(client.open(MessageLogger::PANEL).tab("Discord").shows("Step 1 / 3"), "the address left its file too");
}

#[test]
fn a_line_reaches_discord_with_the_real_face_of_who_said_it() {
    let mut client = with_webhook(connected());
    pip_with_a_look(&mut client);
    client.says("Pip", "hello *there* @everyone");
    client.wait(Duration::from_secs(1));
    let bodies = posts(&client);
    assert_eq!(bodies.len(), 1, "{:?}", client.done());
    let face = format!("https://www.habbo.com/habbo-imaging/avatarimage?figure={FIGURE}&gender=F&headonly=1");
    assert!(bodies[0].contains(r#""name":"Pip""#) && bodies[0].contains(&face), "{}", bodies[0]);
    assert!(bodies[0].contains(r#""description":"hello \\*there\\* @everyone""#), "{}", bodies[0]);
    assert!(bodies[0].contains(r#""allowed_mentions":{"parse":[]}"#), "{}", bodies[0]);
}

#[test]
fn each_hotel_gets_the_faces_of_its_own_imager() {
    let mut client = with_webhook(connected());
    client.when(|| Hotel.name(), Some(HotelName::ComBr));
    pip_with_a_look(&mut client);
    client.says("Pip", "oi");
    client.wait(Duration::from_secs(1));
    assert!(posts(&client)[0].contains("https://www.habbo.com.br/habbo-imaging/avatarimage?figure="));
}

#[test]
fn where_messages_go_decides_discord_and_logs() {
    let mut client = Client::with(only_logs());
    client.says("Pip", "only here");
    client.wait(Duration::from_secs(3));
    assert!(posts(&client).is_empty());
    assert_eq!(lines_kept(&client), 1);
    let mut client = with_webhook(MessageLogger { route: Route::OnlyDiscord, ..connected() });
    client.says("Pip", "only there");
    client.wait(Duration::from_secs(1));
    assert_eq!(posts(&client).len(), 1);
    assert_eq!(lines_kept(&client), 0);
    let mut client = with_webhook(connected());
    client.says("Pip", "both");
    client.wait(Duration::from_secs(1));
    assert_eq!((posts(&client).len(), lines_kept(&client)), (1, 1));
}

#[test]
fn where_messages_go_is_the_same_switch_in_logs_and_settings() {
    let mut client = with_webhook(connected());
    client.says("Pip", "hello");
    client.open(MessageLogger::PANEL).tab("Logs").pick("Where messages go", "Only Logs");
    assert_eq!(client.plugin().route, Route::OnlyLogs);
    client.open(MessageLogger::PANEL).tab("Settings").pick("Where messages go", "Only Discord");
    assert_eq!(client.plugin().route, Route::OnlyDiscord);
    assert!(client.open(MessageLogger::PANEL).tab("Logs").shows("New messages are not kept. What was saved before can still be searched."));
}

#[test]
fn what_is_turned_off_is_neither_sent_nor_kept() {
    let mut client = with_webhook(MessageLogger { logs_chat: false, logs_arrivals: false, ..connected() });
    client.says("Pip", "hello");
    client.enters("Bob");
    client.shouts("Pip", "HEY");
    client.wait(Duration::from_secs(1));
    let bodies = posts(&client);
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].contains("[Shout] Pip") && !bodies[0].contains("hello") && !bodies[0].contains("Bob"), "{}", bodies[0]);
    assert_eq!(lines_kept(&client), 1);
}

#[test]
fn my_whispers_are_sent_and_kept_once_with_who_they_went_to() {
    let mut client = with_webhook(connected());
    let me = client.me();
    client.happens(Speech::new("see you".to_owned(), Voice::Whisper, "Pip".to_owned(), Bubble::Normal));
    let echo = Line::new(
        Some(me.clone()),
        me.name.clone(),
        Speaker::User,
        true,
        "see you".to_owned(),
        Voice::Whisper,
        Bubble::Normal,
        None,
        None,
        false,
    );
    client.happens(echo);
    client.whispers("Pip", "ok!");
    client.wait(Duration::from_secs(1));
    let bodies = posts(&client);
    assert_eq!(bodies[0].matches("see you").count(), 1, "{}", bodies[0]);
    assert!(bodies[0].contains(&format!("[Whisper] {} → Pip", me.name)) && bodies[0].contains(&format!("[Whisper] Pip → {}", me.name)));
    assert_eq!(lines_kept(&client), 2);
}

#[test]
fn a_burst_is_joined_and_sent_at_a_steady_pace() {
    let mut client = with_webhook(connected());
    for number in 0..30 {
        client.says("Pip", &format!("line {number}"));
    }
    client.wait(Duration::from_secs(1));
    let first = posts(&client);
    assert_eq!(first.len(), 1);
    assert!(first[0].contains("line 0") && first[0].contains("line 29") && first[0].contains("<t:"), "{}", first[0]);
    client.wait(Duration::from_secs(10));
    assert_eq!(posts(&client).len(), 1, "it waits for Discord to answer");
    client.page_replies_json(HOOK, 204, "");
    client.says("Pip", "after");
    client.wait(Duration::from_secs(1));
    assert_eq!(posts(&client).len(), 1, "it pauses between two messages");
    client.wait(Duration::from_secs(2));
    assert_eq!(posts(&client).len(), 2);
}

#[test]
fn when_discord_asks_to_wait_the_same_lines_go_again_after_that_time() {
    let mut client = with_webhook(connected());
    client.says("Pip", "hello");
    client.wait(Duration::from_secs(1));
    client.page_replies(HOOK, waits(429, "8"));
    client.wait(Duration::from_secs(7));
    assert_eq!(posts(&client).len(), 1, "it waits what Discord said");
    client.wait(Duration::from_secs(2));
    let bodies = posts(&client);
    assert_eq!(bodies.len(), 2);
    assert_eq!(bodies[0], bodies[1]);
}

#[test]
fn a_deleted_webhook_stops_discord_but_keeps_the_logs() {
    let mut client = with_webhook(connected());
    client.says("Pip", "hello");
    client.wait(Duration::from_secs(1));
    client.page_replies_json(HOOK, 404, "{}");
    assert!(client.done().iter().any(|done| done.contains("Chat.notice") && done.contains("stopped sending")));
    client.says("Pip", "again");
    client.wait(Duration::from_secs(10));
    assert_eq!(posts(&client).len(), 1);
    assert_eq!(lines_kept(&client), 2);
}

struct Server {
    client: Client<MessageLogger>,
}

impl Server {
    fn reply(&mut self, address: &str, json: &str) {
        self.client.page_replies_json(&format!("{API}{address}"), 200, json);
    }

    fn connected() -> Self {
        let mut server =
            Self { client: Client::with(MessageLogger { method: Method::Bot, has_seen_discord: true, ..MessageLogger::default() }) };
        with_token(&mut server.client, TOKEN);
        server.reply("/oauth2/applications/@me", &format!(r#"{{"id": "42", "name": "Logger", "owner": {{"id": "{OWNER}"}}}}"#));
        server.reply("/users/@me", r#"{"id": "42", "bot": true}"#);
        server.reply("/users/@me/guilds", r#"[{"id": "9", "name": "Home"}]"#);
        server.reply("/guilds/9/channels", "[]");
        server.reply("/guilds/9/channels", r#"{"id": "100", "type": 4, "name": "Message Logger"}"#);
        server.reply("/guilds/9/channels", r#"{"id": "101", "type": 0, "name": "logs-me-us", "parent_id": "100"}"#);
        server.reply("/channels/101/messages", r#"{"id": "1"}"#);
        server
    }
}

#[test]
fn a_bot_in_one_server_starts_there_and_sends_a_test_without_copying_any_id() {
    let server = Server::connected();
    let client = &server.client;
    assert!(client.plugin().bot.is_ready() && client.plugin().check == Check::Passed);
    assert_eq!(
        (client.plugin().guild.as_str(), client.plugin().category.as_str(), client.plugin().logs_channel.as_str()),
        ("9", "100", "101")
    );
    let made = bodies_tagged(client, "bot:", &format!("{API}/guilds/9/channels"));
    assert!(made.iter().any(|body| body.contains(r#""name":"Message Logger · Me (us)""#) && body.contains(r#""type":4"#)), "{made:?}");
    let signed = format!(r#"("Authorization", "Bot {TOKEN}")"#);
    assert!(client.done().iter().any(|done| done.contains(&signed) && done.contains("User-Agent")), "{:?}", client.done());
}

#[test]
fn a_bot_without_a_server_offers_its_invite() {
    let mut client = Client::with(MessageLogger { method: Method::Bot, has_seen_discord: true, ..MessageLogger::default() });
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord");
    assert!(window.shows("Make your bot") && !window.is_enabled("Connect the bot"));
    window.write("Token of the bot", "two words");
    assert!(window.shows("This is not a token") && !window.is_enabled("Connect the bot"));
    with_token(&mut client, &format!("Bot {TOKEN}"));
    client.page_replies_json(&format!("{API}/oauth2/applications/@me"), 200, r#"{"id": "42", "owner": {"id": "7"}}"#);
    client.page_replies_json(&format!("{API}/users/@me"), 200, r#"{"id": "42", "bot": true}"#);
    client.page_replies_json(&format!("{API}/users/@me/guilds"), 200, "[]");
    client.open(MessageLogger::PANEL).tab("Discord").click("Open the invite");
    assert!(client.did(|| Web.open("https://discord.com/oauth2/authorize?client_id=42&scope=bot&permissions=93264")));
    assert!(!client.done().iter().any(|done| done.contains("Bot Bot")), "the prefix pasted with the token is not written twice");
}

#[test]
fn a_wrong_token_is_told_asked_for_again_and_forgotten() {
    let mut client = Client::with(MessageLogger { method: Method::Bot, has_seen_discord: true, ..MessageLogger::default() });
    with_token(&mut client, TOKEN);
    client.page_replies_json(&format!("{API}/oauth2/applications/@me"), 401, r#"{"message": "401: Unauthorized"}"#);
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord");
    assert!(window.shows("Discord does not know this token") && window.shows("Token of the bot"));
    client.forget();
    client.restart();
    assert_eq!(asked(&client, &format!("{API}/oauth2/applications/@me")), 0, "a token Discord does not know is not tried again");
}

#[test]
fn a_bot_that_did_not_reach_discord_connects_again_with_its_saved_token() {
    let mut client = Client::with(MessageLogger { method: Method::Bot, has_seen_discord: true, ..MessageLogger::default() });
    with_token(&mut client, TOKEN);
    for _ in 0..4 {
        client.page_replies_json(&format!("{API}/oauth2/applications/@me"), 503, "{}");
        client.wait(Duration::from_secs(20));
    }
    assert_eq!(asked(&client, &format!("{API}/oauth2/applications/@me")), 4, "it tries again a few times by itself");
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Discord");
    assert!(window.shows("A token is saved") && window.is_enabled("Connect the bot"));
    window.write("Token of the bot", "two words");
    assert!(window.shows("This is not a token") && !window.is_enabled("Connect the bot"));
    window.write("Token of the bot", "").click("Connect the bot");
    assert_eq!(asked(&client, &format!("{API}/oauth2/applications/@me")), 5);
    let signed = format!(r#"("Authorization", "Bot {TOKEN}")"#);
    assert_eq!(client.done().iter().filter(|done| done.contains(&signed)).count(), 5, "{:?}", client.done());
}

#[test]
fn a_bot_connects_again_as_the_avatar_who_logs_in() {
    let mut server = Server::connected();
    server.client.when(|| Me.about(), Some(Myself { name: "Ann".to_owned(), ..Myself::default() }));
    server.client.wait(Duration::from_secs(1));
    assert_eq!(asked(&server.client, &format!("{API}/oauth2/applications/@me")), 1, "a new avatar does not use the bot of another");
    server.client.open(MessageLogger::PANEL).tab("Discord").click("Use the Discord of Me");
    server.client.wait(Duration::from_secs(1));
    assert_eq!(asked(&server.client, &format!("{API}/oauth2/applications/@me")), 2, "it asks Discord again with the same token");
    server.reply("/oauth2/applications/@me", &format!(r#"{{"id": "42", "name": "Logger", "owner": {{"id": "{OWNER}"}}}}"#));
    server.reply("/users/@me", r#"{"id": "42", "bot": true}"#);
    server.reply("/users/@me/guilds", r#"[{"id": "9", "name": "Home"}]"#);
    server.client.wait(Duration::from_secs(2));
    let of_me = r#"[{"id": "100", "type": 4, "name": "Message Logger · Me (us)"}, {"id": "101", "type": 0, "name": "logs-me-us", "parent_id": "100"}]"#;
    server.reply("/guilds/9/channels", of_me);
    server.reply("/guilds/9/channels", r#"{"id": "200", "type": 4, "name": "Message Logger · Ann (us)"}"#);
    server.reply("/guilds/9/channels", r#"{"id": "201", "type": 0, "name": "logs-ann-us", "parent_id": "200"}"#);
    let plugin = server.client.plugin();
    assert!(plugin.bot.is_ready());
    assert_eq!((plugin.category.as_str(), plugin.logs_channel.as_str()), ("200", "201"), "Ann has her own category and logs");
    let made = bodies_tagged(&server.client, "bot:", &format!("{API}/guilds/9/channels"));
    assert!(made.iter().any(|body| body.contains(r#""name":"Message Logger · Ann (us)""#)), "{made:?}");
    assert!(made.iter().any(|body| body.contains(r#""name":"logs-ann-us""#) && body.contains(r#""parent_id":"200""#)), "{made:?}");
    assert!(!server.client.open(MessageLogger::PANEL).tab("Discord").shows("Talking with Discord"));
}

#[test]
fn a_disconnected_bot_forgets_its_token() {
    let mut server = Server::connected();
    server.client.open(MessageLogger::PANEL).tab("Discord").click("Disconnect");
    server.client.say_yes();
    server.client.forget();
    server.client.restart();
    assert_eq!(asked(&server.client, &format!("{API}/oauth2/applications/@me")), 0);
    assert!(server.client.open(MessageLogger::PANEL).tab("Discord").shows("Step 1 / 3"));
}

#[test]
fn a_whisper_gets_its_own_channel_and_the_answer_in_discord_reaches_the_hotel() {
    let mut server = Server::connected();
    server.client.is_here("Pip");
    server.client.whispers("Pip", "hey you");
    server.client.wait(Duration::from_secs(2));
    let made = bodies_tagged(&server.client, "bot:", &format!("{API}/guilds/9/channels"));
    assert!(made.iter().any(|body| body.contains(r#""name":"me-pip-us""#) && body.contains("target:Pip")), "{:?}", server.client.done());
    server.reply("/guilds/9/channels", r#"{"id": "200", "type": 0, "name": "me-pip-us", "parent_id": "100", "topic": "target:Pip"}"#);
    assert_eq!(asked(&server.client, &format!("{API}/channels/200/messages")), 1, "the whisper is posted in its channel");
    server.reply("/channels/200/messages", r#"{"id": "201"}"#);
    server.client.wait(Duration::from_secs(2));
    let mine = format!(
        r#"[{{"id": "300", "author": {{"id": "{OWNER}"}}, "content": "see you at 8"}}, {{"id": "301", "author": {{"id": "8"}}, "content": "a stranger"}}]"#
    );
    server.reply("/channels/200/messages", &mine);
    assert!(server.client.did(|| Chat.whisper("Pip", "see you at 8")));
    assert!(!server.client.did(|| Chat.whisper("Pip", "a stranger")), "only the owner of the bot is heard");
    assert_eq!(asked(&server.client, &format!("{API}/channels/200/messages/300")), 1, "the message written in Discord is removed");
}

#[test]
fn an_answer_that_cannot_reach_the_hotel_stays_in_discord_with_a_cross() {
    let mut server = Server::connected();
    server.client.is_here("Pip");
    server.client.whispers("Pip", "hey you");
    server.client.wait(Duration::from_secs(2));
    server.reply("/guilds/9/channels", r#"{"id": "200", "type": 0, "name": "me-pip-us", "parent_id": "100", "topic": "target:Pip"}"#);
    server.reply("/channels/200/messages", r#"{"id": "201"}"#);
    server.client.leaves("Pip");
    server.client.wait(Duration::from_secs(2));
    server.reply("/channels/200/messages", &format!(r#"[{{"id": "300", "author": {{"id": "{OWNER}"}}, "content": "still there?"}}]"#));
    assert!(!server.client.did(|| Chat.whisper("Pip", "still there?")));
    assert_eq!(asked(&server.client, &format!("{API}/channels/200/messages/300")), 0, "it is not removed");
    assert_eq!(asked(&server.client, &format!("{API}/channels/200/messages/300/reactions/%E2%9D%8C/@me")), 1, "{:?}", server.client.done());
    let answers = bodies_tagged(&server.client, "bot:", &format!("{API}/channels/200/messages"));
    let answer = answers.iter().find(|body| body.contains(r#""message_id":"300""#));
    assert!(answer.is_some_and(|body| body.contains("Not sent: Pip is not in the room.")), "{answers:?}");
}

#[test]
fn the_bot_answers_when_it_cannot_speak_out_of_a_room() {
    let mut server = Server::connected();
    server.client.when(|| Room.info(), None);
    server.client.wait(Duration::from_secs(31));
    server.reply("/channels/101/messages", &format!(r#"[{{"id": "500", "author": {{"id": "{OWNER}"}}, "content": "hello room"}}]"#));
    assert!(!server.client.did(|| Chat.say("hello room")));
    let answers = bodies_tagged(&server.client, "bot:", &format!("{API}/channels/101/messages"));
    let answer = answers.iter().find(|body| body.contains(r#""message_id":"500""#));
    assert!(answer.is_some_and(|body| body.contains("Not sent: you are not in a room.") && !body.contains("flags")), "{answers:?}");
}
#[test]
fn what_you_say_yourself_reaches_discord_without_a_notification() {
    let mut client = with_webhook(connected());
    client.says("Me", "typed by me");
    client.wait(Duration::from_secs(3));
    client.page_replies_json(HOOK, 204, "");
    client.says("Pip", "from somebody else");
    client.says("Me", "and me again");
    client.wait(Duration::from_secs(3));
    let sent = posts(&client);
    let mine = sent.iter().find(|body| body.contains("typed by me"));
    let together = sent.iter().find(|body| body.contains("from somebody else"));
    assert!(mine.is_some_and(|body| body.contains(r#""flags":4096"#)), "{sent:?}");
    assert!(together.is_some_and(|body| body.contains("and me again") && !body.contains("flags")), "{sent:?}");
}

#[test]
fn what_goes_to_discord_is_in_the_language_of_the_hotel() {
    let mut client = with_webhook(connected());
    client.hotel_speaks("pt");
    client.enters("Pip");
    client.whispers("Pip", "oi");
    client.wait(Duration::from_secs(3));
    let sent = posts(&client).concat();
    assert!(sent.contains("[Entrou] Pip") && sent.contains("entrou no quarto") && sent.contains("[Sussurro] Pip"), "{sent}");
}

#[test]
fn the_channels_of_the_bot_explain_themselves_in_the_language_of_the_hotel() {
    let mut server = Server::connected();
    server.client.hotel_speaks("pt");
    server.client.is_here("Pip");
    server.client.whispers("Pip", "oi");
    server.client.wait(Duration::from_secs(2));
    let made = bodies_tagged(&server.client, "bot:", &format!("{API}/guilds/9/channels"));
    assert!(made.iter().any(|body| body.contains("Sussurros de Me e Pip. Escreva aqui") && body.contains("target:Pip")), "{made:?}");
}
#[test]
fn the_logs_channel_speaks_shouts_and_whispers_in_the_room() {
    let mut server = Server::connected();
    server.client.is_here("Bob");
    server.client.wait(Duration::from_secs(31));
    let said = format!(
        r#"[{{"id": "500", "author": {{"id": "{OWNER}"}}, "content": "hello room"}}, {{"id": "501", "author": {{"id": "{OWNER}"}}, "content": ":shout HEY"}}, {{"id": "502", "author": {{"id": "{OWNER}"}}, "content": ":w Bob psst"}}, {{"id": "503", "author": {{"id": "1", "bot": true}}, "content": "from a bot"}}]"#
    );
    server.reply("/channels/101/messages", &said);
    assert!(
        server.client.did(|| Chat.say("hello room"))
            && server.client.did(|| Chat.shout("HEY"))
            && server.client.did(|| Chat.whisper("Bob", "psst"))
    );
    assert!(!server.client.did(|| Chat.say("from a bot")));
}

#[test]
fn the_bot_finds_its_channels_again_after_a_restart() {
    let mut server = Server::connected();
    server.client.restart();
    server.reply("/oauth2/applications/@me", r#"{"id": "42", "owner": {"id": "7"}}"#);
    server.reply("/users/@me", r#"{"id": "42", "bot": true}"#);
    server.reply("/users/@me/guilds", r#"[{"id": "9", "name": "Home"}]"#);
    let channels = r#"[{"id": "100", "type": 4, "name": "Message Logger · Me (us)"}, {"id": "101", "type": 0, "name": "logs-me-us", "parent_id": "100", "last_message_id": "150"},
        {"id": "200", "type": 0, "name": "me-pip-us", "parent_id": "100", "topic": "Whispers. target:Pip", "last_message_id": "250"},
        {"id": "201", "type": 0, "name": "me-pip-us", "parent_id": "100", "topic": "target:Mallory"}]"#;
    server.reply("/guilds/9/channels", channels);
    assert!(server.client.plugin().bot.is_ready() && server.client.plugin().bot.people() == 1);
    server.client.whispers("Pip", "again");
    server.client.wait(Duration::from_secs(2));
    assert_eq!(asked(&server.client, &format!("{API}/guilds/9/channels")), 4, "no new channel for Pip");
}

#[test]
fn a_bot_that_is_asked_to_wait_waits() {
    let mut server = Server::connected();
    let posted = |server: &Server| bodies_tagged(&server.client, outbox::TAG, &format!("{API}/channels/101/messages")).len();
    server.client.wait(Duration::from_secs(3));
    server.reply("/channels/101/messages", "[]");
    server.client.says("Pip", "hello");
    server.client.wait(Duration::from_secs(1));
    server.client.page_replies(&format!("{API}/channels/101/messages"), waits(429, "5"));
    server.client.wait(Duration::from_secs(4));
    assert_eq!(posted(&server), 2, "the test, and the line once");
    server.client.wait(Duration::from_secs(2));
    assert_eq!(posted(&server), 3);
}

#[test]
fn the_logs_are_saved_by_day_and_read_again_after_a_restart() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    client.says("Pip", "remember me");
    client.whispers("Bob", "a secret");
    client.wait(Duration::from_secs(20));
    client.restart();
    at_today(&mut client);
    assert_eq!(lines_kept(&client), 0, "no file is read while it starts");
    client.wait(Duration::from_secs(1));
    assert_eq!(lines_kept(&client), 2);
    assert_eq!(client.plugin().journal.days().into_iter().collect::<Vec<_>>(), [day_of_text("2030-06-03").unwrap_or_default()]);
    let mut window = client.open(MessageLogger::PANEL);
    assert!(window.shows("remember me") && window.shows("a secret"));
}

#[test]
fn the_logs_of_version_1_2_become_text_files_one_each_tick() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    let line = |at: i64, text: &str| {
        format!(
            r#"[{{"at":{at},"kind":"Shout","look":{{"figure":"{FIGURE}","gender":"Female"}},"room":"Café","text":"{text}","to":"","who":"Pip"}}]"#
        )
    };
    Storage.write_bytes("log-2030-06-02-000.json", line(TODAY_AT_NOON - 86_400, "from yesterday").as_bytes());
    Storage.write_bytes("log-2030-06-03-000.json", line(TODAY_AT_NOON, "from today").as_bytes());
    Storage.write_bytes("index.json", br#"[{"day":1,"part":0,"count":9}]"#);
    client.restart();
    at_today(&mut client);
    client.wait(Duration::from_secs(1));
    assert_eq!(lines_kept(&client), 2);
    client.says("Bob", "and a new one");
    client.wait(Duration::from_secs(20));
    let names: Vec<String> = Storage.names().into_iter().filter(|name| name != "avatars.json").collect();
    assert_eq!(names, ["index.txt", "log-2030-06-02-000.txt", "log-2030-06-03-000.txt"]);
    client.restart();
    at_today(&mut client);
    client.wait(Duration::from_secs(1));
    client.open(MessageLogger::PANEL).tab("Logs");
    client.wait(Duration::from_secs(2));
    let mut window = client.open(MessageLogger::PANEL);
    assert!(window.shows("from yesterday") && window.shows("from today") && window.shows("and a new one"), "{}", window.story());
}

#[test]
fn turning_the_saving_on_writes_a_few_files_each_time() {
    let mut client = Client::with(MessageLogger { keeps_logs: false, ..only_logs() });
    at_today(&mut client);
    for number in 0..CHUNK * 5 {
        client.says("Pip", &number.to_string());
    }
    client.open(MessageLogger::PANEL).tab("Settings").toggle("Save the logs when the client closes");
    let files = || Storage.names().iter().filter(|name| name.starts_with("log-")).count();
    let mut first = 0;
    for _ in 0..10 {
        client.wait(Duration::from_millis(500));
        first = files();
        if first > 0 {
            break;
        }
    }
    assert!((1..=2).contains(&first), "{first} files at once");
    client.wait(Duration::from_secs(10));
    assert_eq!(files(), 5);
}

#[test]
fn the_files_are_the_truth_when_the_client_closes_before_the_index_is_written() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    for number in 0..CHUNK + 50 {
        client.says("Pip", &number.to_string());
    }
    client.wait(Duration::from_secs(3));
    client.restart();
    at_today(&mut client);
    assert_eq!(client.plugin().journal.chunks.len(), 2);
    client.wait(Duration::from_secs(1));
    let journal = &client.plugin().journal;
    assert_eq!((journal.lines(), journal.chunks.len(), journal.has_rebuilds()), (CHUNK + 50, 2, false));
    assert!(client.open(MessageLogger::PANEL).shows("250 lines kept, 1 day"));
}

#[test]
fn a_big_search_reads_one_file_at_a_time_and_never_while_drawing() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    for number in 0..CHUNK * 6 {
        client.says("Pip", &format!("line {number}"));
    }
    client.wait(Duration::from_secs(20));
    client.restart();
    at_today(&mut client);
    client.wait(Duration::from_secs(1));
    let day = client.plugin().journal.chunks[0].day;
    let cached = |client: &Client<MessageLogger>| (0..6).filter(|part| client.plugin().journal.is_cached((day, *part))).count();
    assert_eq!(cached(&client), 1, "only the newest file is read when it starts");
    let mut window = client.open(MessageLogger::PANEL);
    window.write("Search", "line");
    assert!(window.shows("reading"), "{}", window.story());
    assert!(cached(&client) <= 2, "drawing the window opens no file");
    client.wait(Duration::from_secs(3));
    assert_eq!(cached(&client), 6);
    let mut window = client.open(MessageLogger::PANEL);
    assert!(window.shows(&format!("{} found", CHUNK * 6)) && window.shows("showing 1-100"), "{}", window.story());
}

#[test]
fn with_two_avatars_in_a_room_only_the_first_sends_what_is_said_there() {
    let mut client = with_webhook(connected());
    let me = client.me().name;
    let mut window = client.open(MessageLogger::PANEL);
    window.tab("Settings").write("Another avatar", "Pip").click("Add");
    window.row("Pip").click("Move up");
    assert!(window.shows(&format!("{me} (playing now)")));
    client.is_here("Pip");
    client.says("Kim", "hello room");
    client.whispers("Kim", "psst");
    client.wait(Duration::from_secs(3));
    let sent = posts(&client).concat();
    assert!(!sent.contains("hello room") && sent.contains("psst"), "{sent}");
    client.page_replies_json(HOOK, 204, "");
    client.leaves("Pip");
    client.says("Kim", "alone now");
    client.wait(Duration::from_secs(3));
    assert!(posts(&client).concat().contains("alone now"));
}

#[test]
fn each_avatar_keeps_its_own_settings_and_discord() {
    let mut client = with_webhook(connected());
    let me = client.me().name;
    let playing = |client: &mut Client<MessageLogger>, name: &str| {
        client.when(|| Me.about(), Some(Myself { name: name.to_owned(), ..Myself::default() }));
        client.wait(Duration::from_millis(300));
        assert!(client.open(MessageLogger::PANEL).tab("Settings").shows(&format!("{name} (playing now)")));
    };
    client.open(MessageLogger::PANEL).tab("Settings").pick("Where messages go", "Only Logs");
    playing(&mut client, "Ann");
    assert_eq!(client.plugin().route, Route::OnlyLogs, "a new avatar starts like the one before");
    client.open(MessageLogger::PANEL).tab("Settings").row("Ann").pick("Where messages go", "Nowhere");
    client.says("Kim", "not kept");
    playing(&mut client, &me);
    assert_eq!(client.plugin().route, Route::OnlyLogs);
    client.says("Kim", "kept");
    assert_eq!(lines_kept(&client), 1);
    client.open(MessageLogger::PANEL).tab("Settings").row("Ann").pick("Where messages go", "Discord and Logs");
    playing(&mut client, "Ann");
    assert_eq!(
        (client.plugin().route, client.plugin().keys.webhook.as_str()),
        (Route::Both, ""),
        "a new avatar does not take the Discord of another"
    );
    assert!(client.open(MessageLogger::PANEL).tab("Discord").shows(&format!("Use the Discord of {me}")));
    client.open(MessageLogger::PANEL).tab("Discord").click(&format!("Use the Discord of {me}"));
    assert_eq!((client.plugin().method, client.plugin().keys.webhook.as_str()), (Method::Webhook, HOOK), "unless the player says so");
    client.restart();
    assert_eq!(client.plugin().route, Route::Both, "it comes back as the avatar playing now");
}

#[test]
fn the_same_name_in_another_hotel_is_another_avatar() {
    let mut client = with_webhook(connected());
    let in_hotel = |client: &mut Client<MessageLogger>, hotel: HotelName| {
        client.when(|| Hotel.name(), Some(hotel));
        client.wait(Duration::from_millis(300));
    };
    client.open(MessageLogger::PANEL).tab("Settings").pick("Where messages go", "Only Logs");
    in_hotel(&mut client, HotelName::ComBr);
    assert_eq!(client.plugin().keys.webhook, "", "the one in Brazil has no Discord yet");
    client.open(MessageLogger::PANEL).tab("Settings").row("Me (playing now)").pick("Where messages go", "Nowhere");
    in_hotel(&mut client, HotelName::Com);
    assert_eq!((client.plugin().route, client.plugin().keys.webhook.as_str()), (Route::OnlyLogs, HOOK));
    in_hotel(&mut client, HotelName::ComBr);
    assert_eq!(client.plugin().route, Route::Nowhere);
    assert_eq!(client.plugin().avatars.len(), 2, "{:?}", client.plugin().avatars);
}

#[test]
fn lines_still_waiting_go_with_the_avatar_before_when_another_logs_in() {
    let mut client = with_webhook(connected());
    client.says("Pip", "first");
    client.wait(Duration::from_secs(1));
    client.says("Pip", "second");
    client.when(|| Me.about(), Some(Myself { name: "Ann".to_owned(), ..Myself::default() }));
    client.wait(Duration::from_millis(300));
    client.page_replies_json(HOOK, 204, "");
    client.says("Pip", "said to Ann");
    client.wait(Duration::from_secs(5));
    assert!(bodies_tagged(&client, outbox::PARTING_TAG, HOOK).concat().contains("second"), "{:?}", client.done());
    assert!(!posts(&client).concat().contains("said to Ann"), "Ann has no Discord yet");
}
#[test]
fn the_list_grows_upward_through_every_line_and_comes_back_to_the_newest() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    for number in 0..260 {
        client.says("Pip", &format!("line {number:03}"));
    }
    let mut window = client.open(MessageLogger::PANEL);
    assert!(window.shows("260 found") && window.shows("showing 1-100") && window.shows("line 160") && !window.shows("line 159"));
    assert!(!window.shows("Show later"));
    window.click("Show earlier");
    assert!(window.shows("showing 1-150") && window.shows("line 110") && !window.shows("line 109"), "older lines go above");
    window.click("Show earlier");
    assert!(window.shows("showing 51-200") && window.shows("line 060") && !window.shows("line 210"), "the newest leave the list");
    for _ in 0..2 {
        window.click("Show earlier");
    }
    assert!(window.shows("showing 111-260") && window.shows("line 000") && !window.shows("Show earlier"));
    window.click("Show later");
    assert!(window.shows("showing 61-210") && window.shows("line 199") && window.shows("line 050") && !window.shows("line 049"));
    window.click("Back to the newest");
    assert!(window.shows("line 259") && window.shows("showing 1-100") && !window.shows("Show later"));
}
#[test]
fn nothing_is_written_when_the_logs_are_not_saved() {
    let mut client = Client::with(MessageLogger { keeps_logs: false, ..only_logs() });
    client.says("Pip", "forget me");
    client.wait(Duration::from_secs(20));
    assert_eq!(lines_kept(&client), 1);
    client.restart();
    assert_eq!(lines_kept(&client), 0);
}

#[test]
fn the_logs_can_be_cleared() {
    let mut client = Client::with(only_logs());
    client.says("Pip", "hello");
    client.wait(Duration::from_secs(20));
    client.open(MessageLogger::PANEL).tab("Settings").click("Clear the logs");
    client.say_yes();
    assert_eq!(lines_kept(&client), 0);
    client.restart();
    assert_eq!(lines_kept(&client), 0);
    assert!(client.open(MessageLogger::PANEL).tab("Logs").shows("No logs yet. What is said around you appears here."));
}

#[test]
fn the_logs_tab_comes_first() {
    let mut client = Client::with(connected());
    assert!(client.open(MessageLogger::PANEL).shows("No logs yet. What is said around you appears here."));
}

#[test]
fn the_logs_read_like_a_chat_with_the_newest_at_the_bottom() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    client.says("Pip", "first line");
    client.says("Bob", "second line");
    client.says("Pip", "third line");
    let story = client.open(MessageLogger::PANEL).story();
    let at = |text: &str| story.find(text).unwrap_or_else(|| panic!("{text} in {story}"));
    assert!(at("first line") < at("second line") && at("second line") < at("third line"), "{story}");
    assert!(story.contains("3 found, newest at the bottom"));
}

#[test]
fn every_line_says_who_spoke_and_joins_say_the_room() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    client.says("Pip", "one");
    client.says("Pip", "two");
    client.says("Pip", "three");
    client.enters("Ann");
    client.enters("Bob");
    let story = client.open(MessageLogger::PANEL).story();
    assert_eq!(story.matches("Room: Test room").count(), 1, "{story}");
    assert_eq!(story.matches("Pip").count(), 3, "{story}");
    assert_eq!(story.matches("joined room Test room").count(), 2, "{story}");
    assert!(story.contains("Ann") && story.contains("Bob"));
}

#[test]
fn the_filters_are_menus_that_say_what_they_hold() {
    let mut client = Client::with(MessageLogger { logs_bots: true, ..only_logs() });
    at_today(&mut client);
    client.says("Pip", "the party is at 8");
    client.shouts("Bob", "WHO WANTS A PET");
    client.whispers("Ann", "come to my room");
    let mut window = client.open(MessageLogger::PANEL);
    assert_eq!(
        (window.value("Days"), window.value("Room"), window.value("Show")),
        ("Every day".into(), "Every room".into(), "Everything".into())
    );
    assert!(!window.shows("June 2030") && !window.shows("Only between them") && !window.shows("Clear the filters"));
    window.pick("Show", "Shouts");
    assert!(window.shows("WHO WANTS A PET") && !window.shows("the party is at 8"));
    window.pick("Room", "Test room");
    assert!(window.shows("WHO WANTS A PET"));
    window.pick("Days", "Yesterday");
    assert!(window.shows("Nothing found with these filters."));
    window.click("Clear the filters");
    assert!(window.shows("3 found, newest at the bottom") && window.value("Room") == "Every room" && window.value("Days") == "Every day");
}

#[test]
fn people_are_chosen_from_who_is_in_the_logs_and_a_conversation_between_them_is_found() {
    let mut client = Client::with(only_logs());
    let me = client.me().name;
    client.whispers("Ann", "hi you");
    client.happens(Speech::new("hi Ann".to_owned(), Voice::Whisper, "Ann".to_owned(), Bubble::Normal));
    client.says("Zed", "hello room");
    client.says("Ann", "hello everybody");
    client.whispers("Bob", "a secret for you");
    let mut window = client.open(MessageLogger::PANEL);
    window.write("People", "an").click("+ Ann");
    assert!(window.shows("3 found, newest at the bottom") && !window.shows("hello room") && window.shows("Ann ×"));
    window.write("People", &me[..2]).click(&format!("+ {me}"));
    assert!(window.shows("4 found, newest at the bottom") && window.shows("a secret for you"));
    window.toggle("Only between them");
    assert!(window.shows("3 found, newest at the bottom") && window.shows("hi Ann") && !window.shows("a secret for you"));
    window.click("Ann ×");
    assert!(!window.shows("Only between them"));
}

#[test]
fn the_search_box_understands_words_and_filters_written_in_it() {
    let local = LocalTime::between(TODAY, TODAY_AT_NOON);
    let entry = |kind: Kind, who: &str, to: &str, text: &str, room: &str, days_ago: i64| {
        Entry::new(TODAY_AT_NOON - days_ago * 86_400, kind, who, text).to(to).room(room)
    };
    let lines = [
        entry(Kind::Say, "Pip", "", "the party is at the pool", "Pool party", 0),
        entry(Kind::Whisper, "Ann", "Me", "see you at the party", "Lobby", 1),
        entry(Kind::Shout, "Bob", "", "PARTY IS OVER", "Lobby", 3),
        entry(Kind::Arrived, "Zed", "", "entered the room", "Lobby", 0),
    ];
    let found = |text: &str| -> Vec<String> {
        let prepared = Query { text: text.to_owned(), ..Query::default() }.prepare(&local);
        lines.iter().filter(|line| prepared.matches(line, &local)).map(|line| line.who.clone()).collect()
    };
    assert_eq!(found("party"), ["Pip", "Ann", "Bob"]);
    assert_eq!(found("party -pool"), ["Ann", "Bob"]);
    assert_eq!(found("\"is over\""), ["Bob"]);
    assert_eq!(found("from:ann"), ["Ann"]);
    assert_eq!(found("to:me"), ["Ann"]);
    assert_eq!(found("with:me party"), ["Ann"]);
    assert_eq!(found("in:lobby is:shout"), ["Bob"]);
    assert_eq!(found("is:join"), ["Zed"]);
    assert_eq!(found("on:today"), ["Pip", "Zed"]);
    assert_eq!(found("on:yesterday"), ["Ann"]);
    assert_eq!(found("before:yesterday"), ["Bob"]);
    assert_eq!(found("after:2030-05-31"), ["Pip", "Ann", "Zed"]);
    assert_eq!(found("after:2030-05-30"), ["Pip", "Ann", "Bob", "Zed"]);
    assert_eq!(found("from:nobody"), Vec::<String>::new());
}

#[test]
fn the_search_box_works_in_the_window() {
    let mut client = Client::with(only_logs());
    at_today(&mut client);
    client.says("Pip", "the party is at 8");
    client.shouts("Bob", "WHO WANTS A PET");
    let mut window = client.open(MessageLogger::PANEL);
    window.write("Search", "from:bob");
    assert!(window.shows("WHO WANTS A PET") && !window.shows("the party is at 8"));
    window.write("Search", "party -8");
    assert!(window.shows("Nothing found with these filters."));
    window.click("?");
    assert!(window.shows("How to search"));
}

#[test]
fn messages_are_grouped_by_day_and_room() {
    let _client = Client::with(only_logs());
    let local = LocalTime::between(TODAY, TODAY_AT_NOON);
    let at = |minutes: i64| TODAY_AT_NOON + minutes * 60;
    let lines = [
        Entry::new(at(-1_500), Kind::Say, "Pip", "yesterday").room("Lobby"),
        Entry::new(at(0), Kind::Say, "Pip", "one").room("Lobby"),
        Entry::new(at(1), Kind::Say, "Pip", "two").room("Lobby"),
        Entry::new(at(20), Kind::Say, "Pip", "much later").room("Lobby"),
        Entry::new(at(21), Kind::Arrived, "Ann", "entered the room").room("Lobby"),
        Entry::new(at(22), Kind::Arrived, "Bob", "entered the room").room("Lobby"),
        Entry::new(at(23), Kind::Say, "Ann", "hi").room("Pool"),
    ];
    let shapes: Vec<String> = blocks(lines.iter().enumerate().map(|(index, entry)| (((0, 0), index), entry)), &local)
        .iter()
        .map(|block| match block {
            Block::Day(day) => format!("day {}", local.day_name(*day)),
            Block::Room(room) => format!("room {room}"),
            Block::Line { entry, .. } => format!("{}: {}", entry.who, entry.text),
        })
        .collect();
    assert_eq!(
        shapes,
        [
            "day Yesterday",
            "room Lobby",
            "Pip: yesterday",
            "day Today",
            "room Lobby",
            "Pip: one",
            "Pip: two",
            "Pip: much later",
            "Ann: entered the room",
            "Bob: entered the room",
            "room Pool",
            "Ann: hi"
        ]
    );
}

#[test]
fn the_calendar_picks_a_day_or_a_range() {
    let mut client = Client::with(only_logs());
    client.when(|| Clock.seconds(), TODAY_AT_NOON - 86_400);
    client.when(|| Clock.now(), Date { day: 2, weekday: Weekday::Sunday, ..TODAY });
    client.says("Pip", "from yesterday");
    at_today(&mut client);
    client.says("Pip", "from today");
    let mut window = client.open(MessageLogger::PANEL);
    assert!(!window.shows("June 2030") && window.shows("2 found, newest at the bottom"));
    window.pick("Days", "Pick on the calendar");
    assert!(window.shows("June 2030") && window.shows("2 found, newest at the bottom"));
    window.click("2");
    assert!(
        window.shows("from yesterday")
            && !window.shows("from today")
            && window.shows("Yesterday")
            && window.shows("Click another day to see every day between them.")
    );
    window.click("3");
    assert!(window.shows("2 found, newest at the bottom") && window.shows("Yesterday - Today"));
    window.click("‹ May");
    assert!(window.shows("May 2030"));
    window.pick("Days", "Today");
    assert!(window.shows("from today") && !window.shows("from yesterday") && !window.shows("May 2030"));
    window.pick("Days", "Pick on the calendar");
    assert!(window.shows("June 2030") && window.shows("from today"), "it opens at the days that were chosen");
}

#[test]
fn the_icon_is_chat_logs_and_the_command_opens_it_too() {
    let mut client = Client::with(only_logs());
    client.click_icon("Chat Logs");
    assert!(client.is_open(MessageLogger::PANEL));
    client.close(MessageLogger::PANEL);
    client.command("logger");
    assert!(client.is_open(MessageLogger::PANEL));
}

#[test]
fn the_menu_of_a_user_searches_their_logs() {
    let mut client = Client::with(only_logs());
    client.says("Pip", "hello");
    client.says("Bob", "bye");
    client.choose("Search their logs", "Pip");
    let mut window = client.open(MessageLogger::PANEL);
    assert!(window.shows("hello") && !window.shows("bye") && window.shows("Pip ×"));
}

#[test]
fn times_are_written_and_counted_as_discord_and_the_calendar_expect() {
    assert_eq!(iso(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso(951_782_400), "2000-02-29T00:00:00Z");
    assert_eq!(iso(-1), "1969-12-31T23:59:59Z");
    assert_eq!(date_of(days_since_1970(2024, 2, 29)), (2024, 2, 29));
    assert_eq!((days_in_month(2024, 2), days_in_month(2023, 2), days_in_month(2030, 12)), (29, 28, 31));
    assert_eq!(weekday_from_monday(days_since_1970(2030, 6, 3)), 0);
    assert_eq!(day_of_text("2030-06-03"), Some(days_since_1970(2030, 6, 3)));
    assert_eq!(day_of_text("2030-13-03"), None);
    let local = Date { year: 2023, month: 11, day: 15, weekday: Weekday::Wednesday, hour: 1, minute: 13, second: 20 };
    let time = LocalTime::between(local, 1_700_000_000);
    assert_eq!((time.clock(1_700_000_000), time.day(1_700_000_000 - 3 * 3_600)), ("01:13:20".to_owned(), time.today - 1));
}

#[test]
fn markdown_of_the_chat_is_shown_as_it_was_written() {
    assert_eq!(escaped("*hi* _there_ <@1> ~~x~~"), r"\*hi\* \_there\_ \<@1\> \~\~x\~\~");
}

#[test]
fn the_queue_never_grows_past_its_limit() {
    let mut outbox = Outbox::default();
    for number in 0..MOST_WAITING + 500 {
        outbox.push(Entry::new(0, Kind::Say, "Pip", &number.to_string()));
    }
    assert_eq!((outbox.waiting(), outbox.skipped), (MOST_WAITING, 500));
}

#[test]
fn joined_lines_stay_within_the_limits_of_discord() {
    let entries: Vec<Entry> = (0..500).map(|_| Entry::new(0, Kind::Say, "Pip", &"a".repeat(300))).collect();
    let (embeds, taken) = lines_together(&entries);
    let total: usize = embeds.iter().map(|embed| embed.description.chars().count()).sum();
    assert!(taken > 10 && taken < 500, "{taken}");
    assert!(total <= 5_800, "{total}");
    assert!(embeds.len() <= 10 && embeds.iter().all(|embed| embed.description.chars().count() <= 1_900));
}

#[test]
fn what_the_bot_makes_in_discord_is_only_seen_by_the_player_and_the_bot() {
    let server = Server::connected();
    let made = bodies_tagged(&server.client, "bot:", &format!("{API}/guilds/9/channels"));
    let hidden = r#""permission_overwrites":[{"id":"9","type":0,"allow":"0","deny":"1024"},{"id":"42","type":1"#;
    assert!(made.len() >= 2 && made.iter().all(|body| body.contains(hidden)), "{made:?}");
    assert!(made.iter().all(|body| body.contains(&format!(r#"{{"id":"{OWNER}","type":1"#))), "the owner sees them: {made:?}");
}

#[test]
fn a_server_that_refuses_the_owner_in_the_channel_still_gets_hidden_ones() {
    let mut server =
        Server { client: Client::with(MessageLogger { method: Method::Bot, has_seen_discord: true, ..MessageLogger::default() }) };
    with_token(&mut server.client, TOKEN);
    server.reply("/oauth2/applications/@me", &format!(r#"{{"id": "42", "name": "Logger", "owner": {{"id": "{OWNER}"}}}}"#));
    server.reply("/users/@me", r#"{"id": "42", "bot": true}"#);
    server.reply("/users/@me/guilds", r#"[{"id": "8", "name": "Work"}, {"id": "9", "name": "Home"}]"#);
    let mut window = server.client.open(MessageLogger::PANEL);
    assert!(window.tab("Discord").shows("Choose the server"), "with two servers it asks which one");
    window.pick("Server", "Home").click("Use this server");
    server.client.wait(Duration::from_secs(2));
    server.reply("/guilds/9/channels", "[]");
    server.client.page_replies_json(
        &format!("{API}/guilds/9/channels"),
        400,
        r#"{"code": 50035, "errors": {"permission_overwrites": {}}}"#,
    );
    let made = bodies_tagged(&server.client, "bot:", &format!("{API}/guilds/9/channels"));
    let again = made.last().expect("the category is asked for again");
    assert!(
        again.contains(r#"{"id":"9","type":0,"allow":"0","deny":"1024"}"#) && !again.contains(&format!(r#""id":"{OWNER}""#)),
        "{made:?}"
    );
}

#[test]
fn an_avatar_that_sends_nowhere_is_not_moved_by_discord() {
    let mut server = Server::connected();
    let reads = |server: &Server| asked(&server.client, &format!("{API}/channels/101/messages"));
    let before = reads(&server);
    server.client.open(MessageLogger::PANEL).tab("Settings").pick("Where messages go", "Nowhere");
    server.client.wait(Duration::from_secs(40));
    assert_eq!(reads(&server), before, "the logs channel is not read any more");
    assert!(!server.client.plugin().bot.is_ready());
}

#[test]
fn disconnecting_the_bot_takes_its_token_from_every_avatar() {
    let mut server = Server::connected();
    server.client.open(MessageLogger::PANEL).tab("Settings").write("Another avatar", "Ann").click("Add");
    assert!(
        server.client.plugin().avatars.iter().any(|avatar| avatar.name == "Ann" && avatar.token == TOKEN),
        "added by hand, it has the same"
    );
    server.client.open(MessageLogger::PANEL).tab("Discord").click("Disconnect");
    server.client.say_yes();
    assert!(server.client.plugin().avatars.iter().all(|avatar| avatar.token.is_empty()), "{:?}", server.client.plugin().avatars);
}

#[test]
fn a_day_that_comes_back_does_not_write_over_its_first_file() {
    let mut journal = crate::journal::Journal::default();
    for (at, day) in [(1, 10), (2, 11), (3, 10)] {
        journal.add(Entry::new(at, Kind::Say, "Pip", "hi"), day);
    }
    let keys: Vec<(i64, u32)> = journal.chunks.iter().map(crate::journal::Chunk::key).collect();
    assert_eq!(keys, [(10, 0), (11, 0), (10, 1)]);
}
