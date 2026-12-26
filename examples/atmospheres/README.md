# Atmospheres

Changes the light of the rooms you visit: sunset, moonlight, candles, disco, dream or film. Only you see it.

Choose it in the button of the bottom bar, or write `:air` and its name in the chat. You can also carry a lantern of any colour.

## What it shows

| | |
|---|---|
| `Atmosphere::new().ambient(…).halo(…).vignette(…)` | the light of the whole room |
| `Light::on(&me).color(…).flicker(…).show()` | a light that goes with a user |
| `id.change(&light)` | moves a light that is already on, twice a second in the disco |
| `#[window]` with `ui.radio`, `ui.slider`, `ui.toggle` and `ui.color` | its window |
| `#[command("air")]` | a command of the chat |
| `Client::with(…)` | its tests, without opening the client |
