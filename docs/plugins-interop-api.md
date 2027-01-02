# Plugins interop and discovery

Superseded by phase 4 of Rustbbo's `docs/assistant.md`: plugins share tools with `#[tool(shared)]`. A shared tool appears in another plugin's AI talk with the owner prefix, the player accepts each pair of plugins, and the tool runs inside the owner plugin with the owner's permissions.

Implemented in Rustbbo PR #65. The commands-based proposal is not used. Agent keeps no hardcoded plugin catalogue: shared tools come from the running plugins.
