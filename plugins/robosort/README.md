# Robosort

Sorts your wired stacks. You need rights over the wired of the room.

| | |
|---|---|
| `:robosort` | opens its window, with the order of the boxes and its options |
| `:sort` | sorts the stack of the box you have selected, or of the next one you click |
| `:sort all` | sorts every stack of the room |
| `:up 2`, `:down 2` | moves a box in its stack, over any other. Without a number, one place |
| `:left`, `:right` | turns the boxes of a stack. With `all`, those of every stack |
| `:undo` | puts the boxes back as they were |
| `:abort` | stops what it is doing |

Select a box and use the keys, which can be changed in the page of the plugin:

| | |
|---|---|
| Alt + W, Alt + S | moves it up or down |
| Alt + A, Alt + D | turns its stack to the left or to the right |
| Alt + Q | sorts its stack |

There is also a menu that opens when a box is clicked. It is off at first, so that it is not in the way.

- A sorted stack has all its boxes looking to the same side. Choose which one in the window, or turn it off.
- The boxes of the same kind keep their order, so nothing changes in a stack with `Execute In Order`.
- `Variable PlaceHolder` and `Variable Capturer` go with the effects, because their place among them matters.
- You can go on building while it works: it looks at the stack before each move, and starts again when it is not as it was.
- A stack where you have moved a box by hand is not sorted while you build, until you ask for it.
- When there is something under the stack, such as a rug or a block, the stack stays on it.
