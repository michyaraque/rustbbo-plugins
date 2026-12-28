# Checkers

A board for two on the same computer. Write `:checkers` and drag your pieces.

It teaches how to draw things the player can move.

| | |
|---|---|
| `ui.canvas(320, 320, \|draw\| …)` | the board |
| `.id(number).draggable()` | a piece that follows the pointer |
| `touch.dropped()` | which piece was left, and how far |
| `.glide()` | it slides to its square, or back when the move is not allowed |
| `draw.layer("squares", …)` | the squares are drawn only once |
| `#[saved]` | the game is there after closing the client |
