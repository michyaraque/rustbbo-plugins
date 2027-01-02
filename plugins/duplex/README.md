# Duplex

Copies a room, or a part of it, and builds it again in another one.

## What it does

- **Saves** an area, the furni you click or the whole room, with what hangs on the walls: place, height, direction, state and
  colour of each furni, the settings of the wired, the variables and the values that the furni have, labels, hidden areas and the
  links between rooms.
- **Shows** the preset before it is built. Click a tile, push it with the arrows, turn it with the wheel. Red is off the floor,
  orange is on other furni and purple is what you are missing. *3D View* shows it alone, drawn by the room itself.
- **Builds** it with the furni of your inventory, of Builders Club or both, and the ones that are already in the room if you want.
  What is left is seen through, with a bar and about how long it still takes.
- **Copies the room too**, if you ask for it and both rooms are yours: floor plan, settings of the room and of the group it has.
  It never creates a group.

Presets are kept in folders. The log says what each build did and what you have to do by hand.

## Stacking tiles

It places the sizes it needs, from your inventory or Builders Club, and picks them up at the end, or when you stop it. Those that
were in the room go back to where they were, and those of the preset stay. If you leave the room while it builds, the ones it had
placed stay there.

## Files

It reads and writes the JSON of G-Presets (up to v1.3.7-wiredfix) and reads the one of `presets`. Use the clipboard buttons or
leave a `.json` in `plugins/duplex.data/`. The client only sees names of plain letters, numbers, `-`, `_` and `.`, without spaces.

## Commands

| | |
|---|---|
| `:duplex` | opens the window |
| `:dbuild [x,y]` | builds the chosen preset, where you click or from a tile |
| `:dsave [name]` | saves an area. `:dsave all [name]` saves the whole room |
| `:dclone` | builds at 0,0 with the floor plan, the settings of the room and the group |
| `:dsettings` | only the settings of the room, the group and the floor plan |
| `:dstop` | stops what it is doing |

## What it repeats

A build places, moves and sets up the furni of the preset one after another, at the pace that the hotel accepts. It only starts
when you ask for it, and it ends by itself, with *Stop*, with `:dstop` or when you leave the room.

## What it does not do

- Contracts (`wf_contract_*`) are not saved by the client for a plugin. They are placed and listed in the log.
- The password of a room is never saved. A room that had one gets the doorbell.
- Chests are placed with their options, never with what was in them. This was only tried with a pretend hotel.

## Where it comes from

- The engine that runs a build step by step, the packing of the presets, the walls, the preview and the window began as those of
  [`presets`](../presets) by -Habbito (MIT). Duplex adds the placement with the arrows, the 3D view, the stacking tiles that come
  and go, the variables of the furni, the floor plan, the room and group settings, hidden areas and links, and the reuse of furni.
- The floor plan and the errors of the wired follow what [`easy-build`](../easy-build) does (MIT).
- The format of the files and the order in which the wired are saved are those of
  [G-Presets](https://github.com/sirjonasxx/G-Presets) by sirjonasxx, and of its *wiredfix* version. It is written again in Rust.
- The small pictures of the furni in the window (`images/furni_*.png`, placed by `src/sprites.bin`) are those of Habbo, taken from
  the files of the hotel. They belong to Sulake and are not under the licence of this plugin. The client draws the furni that
  are not among them, and what is too large for it is a plain block.
- The icon was drawn for this plugin, and the pictures of the shop are of the demo room of the client.

[MIT](LICENSE-MIT)
