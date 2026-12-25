# Plugins

The plugins of [Rustbbo](https://github.com/michyaraque/rustbbo), all of them reviewed. The client shows this list, and installs
and updates them from its own window.

| | |
|---|---|
| [Easy Interaction](plugins/easy-interaction), by cebolla1 | sends commands and opens links with a click |
| [Instant Walk](plugins/instant-walk), by cebolla1 | your avatar starts to walk as soon as you click |
| [Robosort](plugins/robosort), by Roboroads | sorts your wired stacks |

## Write one

You need [Rust](https://rustup.rs). Once:

```
rustup target add wasm32-unknown-unknown
cargo install --git https://github.com/michyaraque/rustbbo cargo_plugin
```

Then, in the `plugins` folder of this repository:

```
cargo plugin new night-light --author Pip
cd night-light
cargo plugin dev
```

The client opens in a demo room with your plugin in it. Save a file and it is loaded again, without closing anything. If the
command does not find the client, say once where it is with `--client <path>`.

```rust
#[plugin]
struct NightLight {
    is_on: bool,
}

#[events]
impl Events for NightLight {
    fn settings_changed(&mut self) {
        if self.is_on { Scenery.light(Color::BLUE, 90) } else { Scenery.usual_light() }
    }
}

#[actions]
impl NightLight {
    /// Makes it night in the room, or day again.
    #[key(Key::F6)]
    #[command("night")]
    fn toggle(&mut self) {
        self.is_on = !self.is_on;
    }
}
```

The [guide](https://github.com/michyaraque/rustbbo/blob/master/docs/plugins.md) has the rest, and its
[recipes](https://github.com/michyaraque/rustbbo/blob/master/docs/plugins/recipes.md) are whole plugins to start from.

## A plugin is its folder

| | |
|---|---|
| `Cargo.toml` | its name, author, version, description, icon, the permissions it asks for and what the shop shows |
| `src/` | its code |
| `images/` | its pictures, used by their file name |
| `pictures/` | up to 4 pictures for the shop |
| `texts/` | its texts in other languages, one file for each |
| `views/` | windows drawn with HTML and CSS, if it has any |
| `README.md` | what it does |

`cargo plugin pack` puts everything in a single `.plugin` file. Drop it on the window of the client and it asks whether to install it.

## Publish it

Open a pull request with your folder. [CONTRIBUTING.md](CONTRIBUTING.md) says what is looked at.
