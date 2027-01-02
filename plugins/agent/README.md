# Agent

An AI assistant that helps you discover installed plugins and read their windows and panels. It can also design rooms, show a plan as blueprints and copy it as a preset for **Ezbuilder** or **Presets**. It plans wired logic, previews the floor in the editor and searches the plugin shop when a capability is missing.

Made by CKGrafico. Needs Rustbbo with the plugins API and the `ai`, `inventory`, `clipboard`, `floor`, `plugins`, `wired`, `users` and `automation` permissions. The AI connection and the keys live in Rustbbo: the player connects the service in AI for plugins and Agent never sees a key.

## Screenshots

![Agent chat and contextual installed plugin cards with each plugin icon](pictures/4-installed-plugins.png)


## What it does

1. Open the chat with the bot icon in the bottom bar or with `:agent`.
2. Choose an AI in **AI for plugins** the first time. The small settings button on the left changes the bot look and what Agent may read; the resize handle enlarges the chat while keeping the message field at the bottom.
3. Tell the bot what you want, for example *a cosy reading corner with what I have*, or click one of the suggested prompts.
4. Agent sends the conversation, the room size and a compact list of the furniture in the room (and of your inventory and the furniture the Builders Club lends in the room, if you allow them) to the AI chosen in Rustbbo. The conversation is remembered, so you can refine the room: *move that chair to the corner*, *raise everything 2 blocks*, *put a lamp on the table*.
5. You can also ask questions. For prices, offers, room value or where to buy a furni, Agent reads the **Furni price** plugin's panel or window through `PluginTools` when it is installed and the player allows it; Agent never reads the marketplace or shop APIs itself. For something no installed plugin does, Agent searches the plugin shop with the client API and tells you which plugin to install from **Plugins > Discover**.
6. The answer is validated: only furniture that exists in the room or in your inventory, inside the room, with no more pieces than you have and with its height. Pieces that cannot be placed are left out and counted. Questions that do not change the layout keep the current plan.
7. The chat is made of cards: message bubbles, suggestion chips, plan summary (pieces, wired boxes, variables), wired results and floor preview cards.
8. **Wired**: ask for a button, a sign, a counter or a small game and Agent adds the wired boxes and their settings to the G-Presets JSON (195 classes from the Wired Club catalog, with variables, conditions, selectors, effects, add-ons and triggers; the 15 classes with multiple free-text fields or unsupported data are not written by this JSON format).
9. **Floor**: ask for a raised platform, a pool or a new shape and Agent shows a preview card; you open the floor editor, preview and save it with buttons in the chat.
10. **Prices and shop**: there is a dedicated **Furni price** plugin. Agent reads its prices through `PluginTools` and relays them; it keeps no price data or market permissions of its own.
11. **Other plugins**: Agent searches installed plugins and reads their windows and panels as text, including prices. After a plan is ready, press **Build with plugins** to let the AI run building plugins and update wired through `Ai.automate`; each plugin still checks its own permissions. The button is the player's explicit approval for that run.
12. **Wired debugging**: ask Agent to inspect a room's wired, trace each trigger, condition, selector and effect, and map variables. It can return a Mermaid diagram in the chat and copy it for an external editor. To make changes, press **Build with plugins** after reviewing the plan.
13. **Mentions**: press the `+` button left of the message field or type `@` to pick an installed plugin or an internal tool such as `@floor-editor`, `@wired-reference` or `@plugin-shop`.
14. The plan appears in the chat before **blueprint furniture in the room** is revealed in stages. Stop pauses it and Continue resumes it. The preview is visible only to you; real construction starts only after you press **Build with plugins**.
15. **Copy preset** copies a G-Presets JSON (with heights in `z`). Asking to save it (for example "save it as bar.json") writes `bar.json` in this plugin's folder (`agent.data`). Use **Ezbuilder -> Library -> From clipboard** and paste it, or leave the file in `presets.data` and restart for **Presets**.

Agent never changes the room while it is designing. After you press **Build with plugins**, the installed builders or `WiredTools` carry out the approved plan, with their own checks and your rights. Agent does not directly move furni, speak, walk or trade.

## Settings (fold at the top of the chat)

- **Include my inventory**: sends the codes, names, sizes and counts of your inventory. Off: only the room is sent.
- **Include Builders Club**: sends the codes, names and sizes of the furniture the Builders Club lends in the room. Default on.
- **Bot shape**: Circle, Squircle, Pebble or Hexagon (like the botijo editor). Default Circle.
- **Bot colour**: Mint, Sky, Cobalt, Lilac, Bubblegum, Cherry, Honey or Lime, with a soft gradient. Default Mint.
- **Show as blueprints**: shows or hides the proposed furniture in the room.
- **Prompt**: the extra instructions you want Agent to follow in every chat.

The bot is drawn in code (no image assets): it floats, blinks and looks around; while thinking it cycles through four loading animations (bouncing dots, orbit spinner, pulse ring, scanning look with orbiting dots), celebrates with a hop and happy eyes when an answer arrives, and shows a red pulse when something fails.

## Current limits

- Floor furniture only, without wall items or furni colours. Height (`z`), wired and floor plans are supported.
- Room designs need a room and available furniture. Plugin questions can be asked without them.
- The floating circular button and movable overlay of web widgets is not part of the Rustbbo plugins API yet: the bot lives in the bottom bar and its chat opens as a client window.

## Skills

Agent does not hardcode other plugins. It uses the client `PluginTools` and `Plugins.search`, and `src/plugins.md` explains how to use them.

## Development

```
cargo plugin check
cargo plugin dev
```


## Model skills

The model is trained with focused skill documents that are compiled into its prompt: `src/guide.md` (output contract), `src/design.md` (room design playbook and archetypes), `src/furni.md` (furniture knowledge rules) and `src/furni_db.rs` (the embedded furniture index that adds each piece's exact description, colours, tags, size, rotations and states to the prompt), `src/wired.md` (wired guide, recipes and checklist) and `src/wired_catalog.md` (generated full Wired Club class catalog) and `src/plugins.md` (how to use other plugins through `PluginTools`, prices and `search_plugins`). `docs/agent-evals.md` lists the quality scenarios checked in demo before changing them.

## Sources

Furniture and wired knowledge draws on:

- https://docs.wiredclub.com.br/ — Wired Club Docs (community Wired documentation, with `llms.txt` and `llms-full.txt`)
- The furniture index shared by cebolla1 (compacted into `src/furni_index.tsv`, with `furni_index_offsets.rs` for lookups).
