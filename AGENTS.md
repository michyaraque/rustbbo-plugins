# Agents

Agent instructions live here, not in a CLAUDE.md. Skills are in `.agents/skills/`.

## Skills

- `.agents/skills/agent/SKILL.md` — how the Agent plugin works, its files, rules, build, pack, demo and live testing commands, and the fan sites used as sources.
- `.agents/skills/agent-wired/SKILL.md` — the G-Presets wired schema, wired class families, sources, template workflow and safe plan to support functional wired output.

## Rules

- Run `cargo plugin check` inside a plugin folder before committing.
- Never invent wired `config` or `options` values: use real templates.
- The user-facing word for the preview is **blueprints**, never "ghosts".
- Never commit real hotel data, tickets, cookies, room names or user names; use the demo hotel for pictures and tests.
- One plugin is one folder in `plugins/`.
