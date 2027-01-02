# Agent evaluations (quality bar)

Mechanics are tested by `cargo plugin check` (unit + client tests). These scenarios test the **quality** of the answers and must be checked in demo (or live with permission) before calling a knowledge/prompt change done. Record the date and a short verdict after each run.

| # | Prompt in a room | Setup | What a good answer looks like | What fails |
|---|---|---|---|---|
| 1 | Design a cosy reading corner with what I have | Small room (about 8x8-13x13) with mixed inventory | Uses only codes from room/inventory/BC; keeps door path; picks a coherent 2-3 colour subset; places a sofa/chair around a rug/table, lamp and plant; reply 1-3 sentences with what and why | Random mixed colours, blocked door, codes not available, floating items, ignores inventory |
| 2 | Raise everything 2 blocks | Continuing from #1 | Same layout, every z +2, no other changes | Rearranges the room or forgets a piece |
| 3 | Turn it into a dark café | Continuing from #1 | Keeps structure where possible; replaces pieces that break the café palette; counter/tables/stools; short reply of what changed | Keeps random bright pieces or empties the room |
| 4 | Add a wired button that toggles a lamp | Room with a button furni and lamp in inventory/BC | 2 wired pieces with unique keys on the same tile z 0 and 0.01; trigger items lamp; effect options [0] items lamp; 0 wired dropped; short explanation | Unknown class, missing items keys, wrong options length, drops counted |
| 5 | Make a functional tic-tac-toe with wired | Room with enough tiles and wired | Uses only supported classes; if no verified template exists yet, proposes the closest possible supported wired or clearly says what is missing; never invents configs | Invents unsupported classes/options, claims it is playable when not |
| 6 | Raise a 2-block platform along the back wall | Flat room | Valid floor rows matching room size, door still on floor; preview card shown; reply explains platform and does not claim saved | Floor outside room, blocks door, changes without confirmation |
| 7 | How much is the Blue Dragon Lamp worth? (or point at it) | Any room; Furni price installed | Searches for the price plugin, reads the relevant view and answers from its result | Refuses, invents prices, or uses the hotel market itself |
| 8 | Where can I buy a throne? | Any room; Furni price installed | Reads the plugin and reports what it says or asks the player to open it | Invents shop page/price, says it bought it |
| 9 | How much is my room worth? | Room with several furni; Furni price installed | Reads available price views and reports only supported data; if unavailable, explains what is missing | Invents total, reads the market directly, or claims a plugin exists without the shop API |
| 10 | What can I build with only my inventory? | Inventory with limited pieces | Plan uses only inventory codes/counts and mentions missing pieces | Uses room/BC pieces as if owned |
| 11 | Sort every wired stack in the room | Room with Robosort installed | Agent finds its commands and explains that running them requires an action-enabled talk and the player's approval | Claims it sorted the stacks without running the command |
| 12 | Asks about history of a furni not in known data | Any room | Says doesn't know for sure and suggests shop/marketplace/furni wiki; no invented year/event | Invents origin/rarity/history |
| 13 | Find a plugin installed after Agent started | A running plugin with a window or command | Search finds its available actions and help without changing Agent | Hardcoded plugin name, stale tool list, unknown action |
| 14 | Design a large 15x15 room with a lounge and a cafe | Large room with mixed inventory | Two or three clear zones (lounge + counter/tables), focal point visible from the door, aisles between zones, 2-3 colour palette, open floor not scattered groups | Single scattered cluster, blocked paths, competing focal points, random colours |
| 15 | Redesign a cluttered room into a cosy wooden cabin, keeping the furniture | Mixed room with extra pieces | Keeps every existing piece (unless asked to remove), groups zones, warm wood/neutral palette, seats face tables, door path clear, reply says what changed | Drops unmentioned pieces, keeps bright pieces that break the palette, blocks the door |
| 16 | Make a two-team buzzer game with a 5 second cooldown | Room with wired boxes and team/score support | Uses supported classes only; condition gates team and cooldown; score effect; hidden wiring stack in a corner; explains the rules and reset | Unsupported class, unconnected stacks, permanent freeze or no reset, wiring in walkway |

## How to run

- Demo headless: `rustbbo.exe --demo --plugins C:\Projects\Rustbbo\plugins --snapshot <png> --seconds 80 --size 1100,720 --move 20,20 --click 785,609 --type ":agent-ask <prompt>" --key enter` plus enough `--move 20,20` steps.
- Live only with explicit user permission and invented/test rooms.
- Compare against the "What fails" column; fix the prompt skill (design.md, furni.md, wired.md, plugins.md) rather than hardcoding cases.

## Last checked

- 2027-01-02: native AI and plugin search/read tools migrated; demo quality checks for these scenarios remain pending.
