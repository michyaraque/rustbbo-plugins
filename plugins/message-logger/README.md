# Message Logger

Keeps the chat around you and your whispers, sends them to your Discord server, and lets you search them by day. `:logger`
or its icon in the bottom bar, Chat Logs, opens it; "Search their logs" in the menu of a user opens the logs of that person.

## Logs

The first tab. At the top, where messages go and what is kept; under it the search, the filters, and the messages, oldest at
the top and newest at the bottom, like a chat. The list opens at the newest line and follows the new ones; scrolling up to
read stops it there, and scrolling back to the end makes it follow again.

- A heading for each day, and the room once each time it changes.
- **Search box**, in the style of Discord's search:

| Write | Finds |
|---|---|
| `party pool` | messages with both words |
| `"is over"` | the words together |
| `-pool` | messages without it |
| `from:pip`, `to:pip`, `with:pip` | said by, whispered to, or either |
| `in:lobby` | rooms whose name has it |
| `is:chat`, `is:shout`, `is:whisper`, `is:bot`, `is:pet`, `is:join`, `is:leave` | one kind |
| `on:today`, `before:yesterday`, `after:2030-06-01` | days |

- **Filters**: Days (every day, today, yesterday, the last 7 or 30 days, or a calendar where only the days with logs can be
  clicked, and a second day makes a range), Room, Show (one kind of line), and People (type a name and pick it from who is in
  the logs; with two or more, "Only between them"). "Clear the filters" puts everything back.
- A name in a line narrows the search to that person. The list scrolls with the wheel, its bar, or by holding it and dragging,
  and the Room menu, once it has 10 rooms or more, has a field to search them.
- Scrolling up to the top of the list brings older lines above, as far back as the search goes, without moving the line you
  read. Past 150 lines the newest leave the list, and Show later and Back to the newest bring them back.
- The search reads the saved files a few at a time, so the client never waits for it.

## Discord

The Discord tab offers two ways. The address of the webhook and the token of the bot are kept in `avatars.json`, in the folder of
the plugin on this computer, apart from its settings, which can be shared. They only go to Discord, and their fields hide what is
pasted. Disconnect deletes them from every avatar that has them, and so does a token Discord does not know.

**Webhook.** Three steps: how to reach Discord, creating a text channel and its webhook, and pasting the address. Connect the
webhook starts sending at once and sends a test message, whose answer shows under Connected. Then it shows what was sent,
what waits and what was skipped, with buttons to test again, change or disconnect the webhook. Discord, Canary, PTB and the old
`discordapp.com` addresses all work; one with `?thread_id=` writes in that thread.

**Bot.** Make an application in the Discord Developer Portal, copy its token with Reset Token, turn on Message Content Intent
and paste the token. Then:

- If the bot is in no server yet, Open the invite adds it, with what it needs: see, write and manage channels and messages.
- A bot in one server starts there; in several, choose the server from a list. Once its channels are ready it sends a test
  message to the logs channel, whose answer shows under Connected. Each avatar gets its own category there,
  `Message Logger · <you> (<hotel>)`, with `logs-<you>-<hotel>`, and a channel `<you>-<person>-<hotel>` for each person you whisper with, the first time you do. Only you,
  the members of the team of the bot and the bot can see them: everybody else in the server is kept out. A category holds 50
  channels, so the next people go to `Message Logger · <you> (<hotel>) 2` and so on. They are found again by their names and
  their topic (`target:<person>`) after a restart. Channels made by version 1.1 are not hidden: delete them in Discord and
  they are made again, hidden.
- Discord to the hotel: in the logs channel a line speaks in the room, `:shout text` shouts and `:w name text` whispers; in
  the channel of a person every line is whispered to them. Once the line reaches the hotel it is deleted in Discord, since the log
  shows it; one that cannot, out of a room or to somebody who is not there, stays with a ❌ and the bot answers it with the reason. Only the owner of the bot, or the
  admins and developers of its team, are heard: anybody else in the server is ignored. With Only Logs or Nowhere the bot is
  stopped, and nothing written in Discord reaches the hotel.
- A channel with a whisper or a line written in it in the last ten minutes is read every 2 seconds for the first minute and
  every 4 after that. Otherwise the logs channel is read every 4 seconds and the others never. Reading what you wrote goes
  before anything else the bot is waiting to send, so it reaches the hotel within a few seconds.
  A channel that wakes up starts from its newest message, so what was written there while it slept is not said. This needs
  the permission `automation`, whose reason tells the player that the avatar speaks by itself and how to stop it.

Lines go in groups every 2.5 seconds, up to 10 with the face of each avatar, or about 60 joined as text when more wait. A group
with only your own lines is sent without a notification, since you know what you wrote. When
Discord asks to wait, the plugin waits what it says, up to a minute. A request of the bot that gets no answer or a server error
goes again up to 3 more times, after 2, 4 and 8 seconds. A webhook kept in the settings by version 1.0 moves to `avatars.json`
the first time the plugin starts.

## Where messages go

"Discord and Logs", "Only Discord", "Only Logs" or "Nowhere", the same choice in the Logs, Discord and Settings tabs. Beside it,
the Logs tab says how many lines are kept and whether Discord is connected.

## Settings

Each avatar has its own settings: what it keeps, where its messages go and its Discord, webhook or bot. They are kept in
`avatars.json` in the plugin's folder. An avatar seen for the first time keeps and sends like the one played before, but has
no Discord until you set one, or press Use the Discord of in the Discord tab to share another avatar's. The same name in two
hotels is two avatars. When another avatar logs in, the lines still waiting go to the Discord of the one before. Use one client
for each plugins folder: two clients on the same folder write over each other's settings and logs.

- What it keeps: chat, shouts, whispers, bots and pets, who enters and leaves.
- **Save the logs when the client closes**: they are written to the plugin's folder (`message-logger.data`, beside the plugin in
  the plugins folder of Rustbbo) every few seconds and when the client closes, one text file for every 200 lines of a day. It reads none of them while it
  starts: the index and the newest file come in the first second, and the JSON files of version 1.2 become text files one each
  half second. Past 6 MB, or
  180 days, the oldest go. Without it, the last 6,000 lines are kept while the client is open.
- **Clear the logs** deletes them all.
- **Your avatars**: each one with where its messages go. When two of them send to the same Discord (the same webhook, or a bot
  in the same server) and are in the same room, only the first one in the list sends what is said there; the others send only
  their own whispers, so that Discord gets each line once. The first one only counts for the kinds of line it keeps, and it has
  to be playing with this plugin. Avatars with another Discord send everything to theirs. The avatar you play with is added by
  itself; one added by hand starts with your Discord. Move up changes the order and Forget deletes the settings of an avatar.
- The avatar pictures in Discord always come from the hotel you are connected to.

## Versions

The version is in `Cargo.toml`, and what changed in each one under `[package.metadata.plugin.news]`.
