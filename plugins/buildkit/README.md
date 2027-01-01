# BuildKit

Tools to build rooms: exact values for each furni, and a bar with the ones you use most.

Version 1.4.0 needs Rustbbo 1.7.1 or later. Dragging a state out of the menu of a slot needs the one after 1.8.0.

## Furni information

Select a furni to see its ID, position, height, rotation and state.

Where you may edit the wired of the room, each one but the ID has two arrows. They send what the wired inspector sends when you change a
value there. With Shift, the height changes by 0.01 instead of 0.1.

The rotation is the `@rotation` of the wired, the same as in the wired inspector: the place of its direction among those the furni has. One
that looks to four sides goes from 0 to 3.

Click the ID to copy it.

X, Y and the state only have buttons when the hotel says that the room has a variable for them. The state is the `@state` of the wired, the
same as in the wired inspector. Where you may not see the wired, it is the number of what the furni draws, which can be another one.

A furni of the wall has the same fields, with where it hangs in the place of its height. They have arrows where you can move it, also
without the wired:

- X and Y are the tile behind the wall.
- The rotation is the wall: 0 the left one, 1 the right one.
- The arrow to the right is how many pixels to the right it is in that tile, from 0 to 32.
- The arrow down is how many pixels down it is. Under 0 it goes up.

The hotel decides whether it can hang there. When it cannot, it stays where it was.

## Bar

Up to 9 groups, each one a tab, with 9 slots each or 18 when a group is expanded with the arrows of its tab, over the chat. Fill a slot by dragging a furni from the inventory, from the menu of a furni of the room, or
by clicking it to search in your furni and in the Builders Club.

- Click a slot, or press Alt with its number, to place several in a row. Escape stops.
- Drag it to the room to place one.
- Right click to open its menu: turn the furni, choose its state, change it for another or take it off the bar. The state is changed where
  you may edit the wired.
- Drag a state out of that menu to the room to place one with it, or to another slot to keep it there too. The menu stays open.
- Right click the tab of a group to empty it, which keeps its name, or to delete it. Undo, in the same menu, brings back the last one as it
  was, until the client is closed.
- The arrows of that menu move the group one place back or on, among the other tabs.
- Z fixes a height for what you place or move. Alt + H does the same, and Alt with the arrows changes it.
- The tile, or Alt + G, places furni also where the hotel does not let them be. It takes a stacking tile there, gives it its height, places
  the furni on it and takes the tile away: to where it was in the room, or to a free corner when it was brought. It is not picked up. You can go on clicking: each furni is seen where it will be, and they are placed one by one.
- The ruler, or Alt + R, shows how high the furni under the pointer is, until you click it again. It is not seen while you place or move one.
- The menu with a plus shows or takes away "Add to the bar" in the menu of the furni of the room.
- The button under the one that folds the bar turns it, to have it vertical at a side of the room.
- Alt + 0 hides the bar.

The stacking tile can be one of the room, of your inventory or of the Builders Club. Choose which in the settings of the plugin. It has to
cover the whole furni. With Z, what is placed this way gets its height even where you may not edit the wired.
