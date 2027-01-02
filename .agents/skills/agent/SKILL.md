---
name: agent
description: Works on the Agent plugin for Rustbbo (an AI room designer chat with blueprint preview, G-Presets export, shared plugin tools and plugin shop search). Use when changing its UI, bot animations, shapes/colours, chat flow, snapshot, preset JSON, translations, tests, packaging or publication.
---

# Agent

Agent is the Rustbbo plugin at `plugins/agent/`. It is written in Rust (WASM) with the Rustbbo plugins API. It has no external image assets for the bot: the character is drawn in code with the Sketch canvas API.

## Layout

- `Cargo.toml` — metadata, permissions, 9-language texts, news.
- `src/lib.rs` — plugin struct, events, commands (`:agent`, `:agent-ask <words>`, toolbar icon), window, native AI talks (`Ai.ask`), shared tools and `search_plugins`, animations.
- `src/room.rs` — snapshot: room pieces, inventory, Builders Club lent furniture, allowed counts.
- `src/prompt.rs` — instructions, message history type and user content.
- `src/guide.md` — output contract and general rules sent to the model.
- `src/design.md` — room design playbook: process, archetypes, composition and follow-up rules.
- `src/furni.md` — furniture knowledge rules (no invented history/rarity, colours/materials).
- `src/furni_db.rs` and `src/furni_index.tsv` — embedded furniture index (description, colours, tags, size, rotations, states) from cebolla1's `furni-index.rar`; `tools/furni_index.py` compacts a new `furni_index.jsonl` into the table.
- `src/wired.md` — wired guide, common classes, recipes and design checklist.
- `src/wired_catalog.md` and `src/wired_catalog.rs` — generated from Wired Club catalog.json: full class catalog and validation rules.
- `src/plugins.md` — how to use shared tools from other plugins, delegate prices to the price plugin and search the plugin shop with `search_plugins`.
- `docs/agent-evals.md` (repo) — quality scenarios to check in demo before/after changing the skills.
- `docs/agent-master-plan.md` (repo) — current status and roadmap.
- `src/plan.rs` — parser and validator of the model JSON, G-Presets output.
- `src/tests.rs` — tests with `plugins::testing::Client`.
- `texts/*.json` — es, pt, de, fr, it, nl, fi, tr (English is the source text in code).
- `images/icon.png` — 40x40 logo (Mint Circle botijo default).
- `pictures/` — real demo screenshots used by the shop page.
- `README.md` — documentation and sources.

## Rules of this plugin

- Never invent behaviour or data: no invented prices, history, rarity, wired configs or plugin actions. Quality comes from the skill files: improve those (and check with docs/agent-evals.md) instead of hardcoding cases.
- The user-facing term for the preview is **blueprints**, never "ghosts".
- Default bot: Circle, Mint. Shapes: Circle, Squircle, Pebble, Hexagon. Colours: Mint, Sky, Cobalt, Lilac, Bubblegum, Cherry, Honey, Lime (botijo palette with gradients).
- Permissions stay minimal: `ai`, `inventory`, `clipboard`, `floor`. Never speak/walk/furni/automation/web/shop.
- All user-visible strings must exist in the 8 `texts/*.json` files. Run `cargo plugin check` to confirm no missing or unused keys.
- No comments in code; small focused modules; strong types.

## Commands

```
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"
cargo plugin check     # clippy + tests + metadata + pictures
cargo plugin pack      # creates dist/agent.plugin
```

Install locally for testing:

```
Copy-Item dist\agent.plugin C:\Projects\Rustbbo\plugins\agent.plugin -Force
```

The plugin stores chats and saved presets in `agent.data` and settings at `agent.settings.json` (fields: prompt, send_inventory, show_ghosts, use_club, shape, color). AI keys stay in Rustbbo, never in the plugin.

## Testing in demo (headless)

Rustbbo demo with all installed plugins (Presets, Ezbuilder, Robosort, BuildKit, Trade calculator, Agent):

```
$args = '--demo --plugins "C:\Projects\Rustbbo\plugins" --snapshot "<png>" --seconds 60 --size 1100,720 --move 20,20 --click 785,609 --type ":agent-ask A prompt" --key enter ... --move 20,20 --click 721,74'
```

Important detail of `--snapshot`: camera/click steps start after `seconds / 3` and run one every 0.6 s, so the number of steps must fit before `seconds`. The "Furni give light now" tutorial opens in demo: close it first with a click at `(785, 609)` (Done). The Agent window close X is at `(721, 74)` once it is on top. With the room visible after closing the window, the blueprints are visible in the room.

Use `:agent-ask <words>` to ask from chat without clicking UI controls. Multiple turns can be simulated with clicks on the prompt field / Send, but focus moves to the plugin window after the first command: type the second prompt in the prompt field.

## Sources (also shown in Settings → Sources)

Furniture and wired knowledge draws on:
- https://docs.wiredclub.com.br/ (Wired Club Docs; LLM index at https://docs.wiredclub.com.br/llms.txt and full text at https://docs.wiredclub.com.br/llms-full.txt)
- The furniture index shared by cebolla1 (embedded as `src/furni_index.tsv`, with `furni_index_offsets.rs` for lookups).

When new knowledge from a website is added to `src/guide.md` or another guide, update this list, the README and the Settings `Sources` fold.
