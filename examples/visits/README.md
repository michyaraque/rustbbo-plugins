# Visits

A chart of how many people there are in the room. Write `:visits`.

It teaches how to draw a chart.

| | |
|---|---|
| `draw.path(points).curved().fill_to(…)` | the line and the colour under it |
| `draw.layer(&self.counts, …)` | the line is drawn again only when there is a new count |
| `.follow_pointer()` | the marker goes to where the pointer is |
| `.glide()` | the marker slides instead of jumping |
| `#[every(EACH)]` | counts the people every ten seconds |
