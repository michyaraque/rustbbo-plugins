---
name: agent-wired
description: Adds functional WIRED support to the Agent plugin (e.g. asking for a working tic-tac-toe room with wired and exporting it as a G-Presets ready for Ezbuilder/Presets). Use when designing, validating, exporting or testing wired boxes, templates and their G-Presets JSON schema.
---

# Wired in Agent

The goal is that a request such as "hazme un 3 en raya funcional con wired" produces both the furniture layout and valid wired boxes in the exported G-Presets JSON, so that Ezbuilder or Presets builds a room where the wired actually works.

## Hard rule

Never invent `config` or `options` values for a wired box. Those values come from the hotel's wired settings protocol and are opaque strings/ints. Use **real templates** captured with Presets/Ezbuilder (or copied from a real G-Presets JSON) and adapt only safe parts (positions, texts, linked furniture ids, variables) with validation.

## G-Presets wired JSON shape

From `plugins/presets/src/format.rs` (`Preset`, `WiredBox`, `PresetFurni`):

```json
{
  "furni": [{"id": 1, "className": "wf_trg_click_furni", "location": {"x": 2, "y": 2, "z": 0}, "rotation": 0}],
  "wired": {
    "triggers":   [],
    "effects":    [],
    "conditions": [],
    "addons":     [],
    "selectors":  [],
    "variables":  [],
    "variables_map": {"name": "id"}
  }
}
```

Each `WiredBox` has: `wiredId` (the id of the wired furni in `furni`), `options` (numbers), `config` (string), `items`, `secondItems`, `furniSources`, `userSources`, `variableIds`, plus optional `delay`, `quantifier`, `filter`, `inverse`, `variableId`. Binding fields can live in `bindings` (`furniId`, `wiredId`, `location`, `rotation`, `altitude`, `state`).

Wired class families (from `presets/src/wired.rs`):
- `wf_trg_`, `wf_proto_trg_` — triggers
- `wf_cnd_`, `wf_proto_cnd_` — conditions
- `wf_act_`, `wf_ltdproto_act_` — effects/actions
- `wf_xtra_` — add-ons
- `wf_slc_` — selectors
- `wf_var_` — variables

## Sources

- https://wiredsnippets.com/ — overviews, guides, interactive courses
- https://www.habbone.fr/wiki/wired — 188 wired boxes, 143 measured in Habbo, settings and behaviour
- https://docs.wiredclub.com.br/ — per-wired reference (functions/classes and data)
- https://habboxwiki.com/Wired and https://habbo.fandom.com/wiki/Wired — descriptions and lists
- https://www.habbobites.com/articles/wired-guides — wired guides
- https://www.easywired.de/ — tutorials and articles
- https://github.com/WiredSpast/G-Presets — original G-Presets format discussion

## How to add it to Agent (plan)

1. **Knowledge**: add `src/wired.md` with a compact catalogue of classes and settings, plus real templates as few-shot examples, included with `include_str!`.
2. **Schema**: extend the model output JSON with `"wired"` (lists per family, `variables_map`). Keep `furni` allowed codes unchanged; wired furni codes (`wf_*`) must be allowed for the wired section.
3. **Validation**: every `wiredId` and `wiredId` reference exists in `furni`; class matches the family; linked `items`/`furniSources` ids exist; `variableId` exists in `variables_map`; reject any wired box whose class has no known template/config footprint; count and report discarded boxes like pieces.
4. **Export**: `preset_json` writes `wired` with the right keys/order; keep `furni` output identical when there are no wired boxes.
5. **Tests**: fixture JSON for a full tic-tac-toe room; unit tests on parsing/validation/round-trip; `Client` test with canned model replies; demo build via Ezbuilder/Presets and live test on habbo.com.br with the user's permission.
6. **Templates**: capture real presets with Presets/Ezbuilder (demo or with user permission in a room with wired rights, including the Builders Club for wired boxes where needed). Store them under `src/templates/` or in tests; record each template's source in README/skill.

## Testing

- `cargo plugin check` (tests + clippy).
- Demo: `rustbbo.exe --demo --plugins C:\Projects\Rustbbo\plugins` with `:agent-ask ...`; copy preset JSON into Presets `presets.data` or Ezbuilder via clipboard and build.
- Live (only with user permission): connect to habbo.com.br with a fresh ticket, build the exported preset in a room with rights, trigger the game (e.g. play tic-tac-toe) and check the wired works.

## Words

The user-facing term for the preview is **blueprints**, never "ghosts".
