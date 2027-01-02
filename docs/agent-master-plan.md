# Agent plan

Updated: 2027-01-02.

Agent is a chat and skills shell for designing rooms. The AI connection and its keys live in Rustbbo (`Ai`); Agent sends its instructions, the room snapshot and its own tools. `PluginTools` lets the AI discover and read other plugins' commands, windows and panels (phase 4 of Rustbbo's `docs/assistant.md`).

## Status

- **Native AI**: Agent uses the services the player connected in **AI for plugins**. It never sees a key and does not store provider configuration.
- **Room design**: validated blueprints, floor previews, wired recipes, heights, missing-piece counts and door warnings.
- **Presets**: copies a G-Presets JSON and can save it in `agent.data`.
- **Prices and shop**: Agent can search for the **Furni price** plugin and read its panels or windows. Agent keeps no market or shop permission.
- **Plugin tools**: Agent declares the `plugins` permission and uses `PluginTools` to search and read installed plugins. The other plugins do not need to declare tools; their commands and views are exposed by the client. Agent's current `Ai.ask` talks do not run commands or touch controls.
- **Plugin shop search**: the client exposes `Plugins.search`, and Agent's `search_plugins` tool queries the plugin shop for capabilities it does not have, telling the player to install a matching plugin from Plugins > Discover.
- **Translations**: nine languages.

## Non-goals

- No provider forms, API keys or local model bridges inside Agent.
- No hardcoded list of other plugins or commands.
- No physical building, placement, use or movement of furniture by Agent.
- No chat messages (`speak` is never requested).

## Next

- Keep the skill files current with demo checks in `docs/agent-evals.md`.
- Improve room design, wired recipes and the furniture index from real demo cases and the cited fan sources.
- Verify safe construction through other plugins after the client supports it and the player explicitly chooses to build.
