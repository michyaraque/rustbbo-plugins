use std::ops::RangeInclusive;

use plugins::prelude::*;

const ROTATION: &str = "-122";
const ALTITUDE: &str = "-123";
const STATE: &str = "@state";
const HUNDREDTHS: f32 = 100.0;
const HIGHEST: i32 = 8_000;
const DIRECTIONS: f64 = 8.0;
/// The pixels of a tile along a wall.
const WALL_TILE: f64 = 32.0;
/// How far up or down the wall can be written.
const FARTHEST: f64 = 999.0;
/// The tile behind the wall of the first one of the room.
const BEHIND: f64 = -1.0;
pub const STEP: f64 = 0.1;
pub const SMALL_STEP: f64 = 0.01;

/// Something the information says about a furni.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trait {
    X,
    Y,
    Height,
    /// How many pixels to the right it is in its tile of the wall.
    Across,
    /// How many pixels down it is on the wall.
    Down,
    Rotation,
    State,
    Id,
}

/// How the player changes a number.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Means<'a> {
    /// With this variable of the wired.
    Wired(&'a str),
    /// Moving the furni, which now hangs here.
    Hand(WallSpot),
}

/// The state the wired read and change, once the hotel has said it. It is not always the number of what the furni draws: a water, for
/// one, draws how it joins the others around it.
pub fn state_of(furni: &Furni) -> Option<i64> {
    furni.wired_values().into_iter().find(|known| known.name == STATE).map(|known| known.value)
}

/// Whether the player can move that furni by hand.
fn can_move(furni: &Furni) -> bool {
    Room.can_build() || Me.about().is_some_and(|me| me.id == furni.owner_id)
}

fn wall_spot_of(furni: &Furni) -> Option<WallSpot> {
    match furni.spot()? {
        FurniSpot::Wall(spot) => Some(spot),
        FurniSpot::Floor(_) => None,
    }
}

/// The rotation of the wired: the place of its direction among those the furni has. One that looks to four sides goes from 0 to 3. On a
/// wall it is 0 on the left one and 1 on the right one.
fn rotation_of(furni: &Furni) -> Option<i32> {
    if let Some(spot) = wall_spot_of(furni) {
        return Some(spot.side as i32);
    }
    let directions = furni.class.shape()?.directions;
    directions.iter().position(|&direction| direction == furni.direction).map(|place| place as i32)
}

/// The rotation to send for the number the player wrote. After the last one comes the first.
fn turned(furni: &Furni, number: f64) -> Option<i32> {
    let last = furni.class.shape()?.directions.len().checked_sub(1)? as i32;
    let place = match number as i32 {
        before if before < 0 => last,
        after if after > last => 0,
        place => place,
    };
    (rotation_of(furni) != Some(place)).then_some(place)
}

impl Trait {
    const ON_FLOOR: &'static [Self] = &[Self::X, Self::Rotation, Self::Y, Self::State, Self::Height, Self::Id];
    const ON_WALL: &'static [Self] = &[Self::X, Self::Rotation, Self::Y, Self::State, Self::Across, Self::Down, Self::Id];

    /// What is said of a furni.
    pub fn of(furni: &Furni) -> &'static [Self] {
        if furni.id.on_wall { Self::ON_WALL } else { Self::ON_FLOOR }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Height => "Height",
            Self::Across => "To the right on the wall",
            Self::Down => "Down on the wall",
            Self::Rotation => "Rotation",
            Self::State => "State",
            Self::Id => "ID",
        }
    }

    pub fn icon(self) -> Image {
        match self {
            Self::X => image!("x.png"),
            Self::Y => image!("y.png"),
            Self::Height => image!("z.png"),
            Self::Across => image!("across.png"),
            Self::Down => image!("down.png"),
            Self::Rotation => image!("rotation.png"),
            Self::State => image!("state.png"),
            Self::Id => image!("id.png"),
        }
    }

    pub fn text(self, furni: &Furni) -> String {
        let at = |read: fn(Tile) -> i32| furni.spot().map(|spot| read(spot.tile()).to_string()).unwrap_or_default();
        let hung = |read: fn(WallSpot) -> i32| wall_spot_of(furni).map(|spot| read(spot).to_string()).unwrap_or_default();
        match self {
            Self::X => at(|tile| tile.x),
            Self::Y => at(|tile| tile.y),
            Self::Height => format!("{:.2}", furni.height),
            Self::Across => hung(|spot| spot.across),
            Self::Down => hung(|spot| spot.down),
            Self::Rotation => rotation_of(furni).unwrap_or(furni.direction as i32).to_string(),
            Self::State => state_of(furni).unwrap_or_else(|| furni.state.into()).to_string(),
            Self::Id => furni.id.to_string(),
        }
    }

    /// The variable of the wired to send. The numbers of the first two are the same in every room; the others are looked for among
    /// those the hotel says the room has.
    pub fn variable(self, known: &[WiredVariable]) -> Option<&str> {
        let name = match self {
            Self::Height => return Some(ALTITUDE),
            Self::Rotation => return Some(ROTATION),
            Self::Id | Self::Across | Self::Down => return None,
            Self::X => "@position.x",
            Self::Y => "@position.y",
            Self::State => STATE,
        };
        let is_one = |variable: &&WiredVariable| variable.holder == Holder::Furni && variable.name == name;
        known.iter().find(is_one).map(|variable| variable.name.as_str())
    }

    /// How the player can change it now, if they can. What says where a furni of the wall hangs is changed by moving it.
    pub fn means<'a>(self, furni: &Furni, known: &'a [WiredVariable], can_edit_wired: bool) -> Option<Means<'a>> {
        match (self, furni.id.on_wall) {
            (Self::X | Self::Y | Self::Across | Self::Down | Self::Rotation, true) => {
                wall_spot_of(furni).filter(|_| can_move(furni)).map(Means::Hand)
            }
            _ => self.variable(known).filter(|_| can_edit_wired).map(Means::Wired),
        }
    }

    pub fn decimals(self) -> u32 {
        if self == Self::Height { 2 } else { 0 }
    }

    /// How much its arrows add. The height goes slower while Shift is held.
    pub fn step(self) -> f64 {
        match self {
            Self::Height if Modifier::Shift.is_held() => SMALL_STEP,
            Self::Height => STEP,
            _ => 1.0,
        }
    }

    pub fn number(self, furni: &Furni) -> f64 {
        self.text(furni).parse().unwrap_or_default()
    }

    /// What can be written in its field.
    pub fn range(self, furni: &Furni) -> Option<RangeInclusive<f64>> {
        let least = if furni.id.on_wall { BEHIND } else { 0.0 };
        let most = match self {
            Self::X => f64::from(Room.info()?.width - 1),
            Self::Y => f64::from(Room.info()?.length - 1),
            Self::Height => f64::from(HIGHEST) / f64::from(HUNDREDTHS),
            Self::Across => return Some(0.0..=WALL_TILE),
            Self::Down => return Some(-FARTHEST..=FARTHEST),
            Self::Rotation => return Some(-1.0..=DIRECTIONS),
            Self::State => return Some(0.0..=f64::from(i32::MAX)),
            Self::Id => return None,
        };
        Some(least..=most)
    }

    /// The value to send for the number the player wrote. Nothing when it is the one it has.
    pub fn written(self, furni: &Furni, number: f64) -> Option<i32> {
        if number == self.number(furni) {
            return None;
        }
        match self {
            Self::Height => Some((number * f64::from(HUNDREDTHS)).round() as i32),
            Self::Rotation => turned(furni, number),
            Self::Id | Self::Across | Self::Down => None,
            Self::X | Self::Y | Self::State => Some(number as i32),
        }
    }

    /// Where a furni of the wall goes for the number the player wrote. Nothing when it is where it hangs.
    pub fn moved(self, spot: WallSpot, number: f64) -> Option<WallSpot> {
        let (number, WallSpot { tile, .. }) = (number as i32, spot);
        let moved = match self {
            Self::X => WallSpot { tile: Tile { x: number, ..tile }, ..spot },
            Self::Y => WallSpot { tile: Tile { y: number, ..tile }, ..spot },
            Self::Across => WallSpot { across: number, ..spot },
            Self::Down => WallSpot { down: number, ..spot },
            Self::Rotation => WallSpot { side: if number.rem_euclid(2) == 0 { WallSide::Left } else { WallSide::Right }, ..spot },
            Self::Height | Self::State | Self::Id => spot,
        };
        (moved != spot).then_some(moved)
    }
}
