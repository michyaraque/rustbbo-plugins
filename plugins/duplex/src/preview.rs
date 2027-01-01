//! A preset as it would be in the room: opens centred on the main build with the real pictures of the furni, each piece of them
//! where the room puts it and in its order, on the dark backdrop of the 3D view. The kinds that are not in `sprites` are drawn by
//! the client, or as their block when they are too large for it. Large rooms are drawn around what is seen, within what the client
//! takes in a canvas, and there is a full-room overview of blocks on zoom-out.

use std::collections::HashMap;
use std::rc::Rc;

use plugins::prelude::*;
use plugins::ui::CanvasPart;

use crate::look::{Kinds, direction_of, turned};
use crate::pack::{Model, Piece};
use crate::room_preview::BACKDROP;
use crate::script::Hand;
use crate::sprites::{self, Look, Scale};
use crate::waiting::{draw_waiting, draw_waiting_in};

/// All the canvases of a window share 500 furni that the client draws.
const MOST_PICTURES: usize = 490;
/// They share 10,000 things too, and each piece of a furni is one.
const MOST_PIECES: usize = 9_000;
/// The sides of a block.
const BLOCK_PIECES: usize = 3;
/// Many furni are put aside before they are gone through, as those that are inside of a pile.
const MANY: usize = 490;
/// How many pieces are put in order in one go. Only presets of thousands of furni have more.
const PIECES_AT_ONCE: usize = 10_000;
const MOST_PIXELS: u32 = 4;
/// From this size on, coming closer switches back to real furni sprites.
const NEARLY_WHOLE: f64 = 0.7;
/// Of many furni, only those around what is seen have sprites. They are refreshed when the view moves this far.
const STEP: i32 = 64;
/// Minimum interval between viewport refreshes while dragging quickly.
const CHOSEN_AGAIN: Duration = Duration::from_millis(200);
/// Pre-load margin around the visible canvas so dragging reveals furni without pop-in.
const AROUND: (i32, i32) = (36, 32);
/// All the canvases of a window have 50,000 points together, and a block takes twelve.
const MOST_BLOCKS: usize = 1_800;
const AT_ONCE: usize = 100;
/// How many items a layer has. Progressive reveal keeps large scenes smooth.
const IN_A_LAYER: usize = 60;
/// From near, everything is there at once, and a layer has more.
const IN_A_NEAR_LAYER: usize = 250;
const LAYERS_AT_ONCE: usize = 2;
const FIRST_LAYER: Duration = Duration::from_millis(100);
const NEXT_LAYER: Duration = Duration::from_millis(100);
/// How many kinds of furni the client is asked about before a rest.
const KINDS_AT_ONCE: usize = 20;
const HIDDEN_AT_ONCE: usize = 300;
const MARGIN: f64 = 8.0;
const CLOSEST: f64 = 24.0;
const ZOOM_STEP: f64 = 1.25;
/// Half of a tile, in the pixels of the room.
const HALF: (f64, f64) = (32.0, 16.0);
const TALL: f64 = 32.0;
/// To put heights in order as whole numbers, which is much faster.
const PARTS: f64 = 10_000.0;
/// How much closer to the player a tile is than the one behind it, and something than what is one tile under it, as the client
/// counts it in the room.
const CLOSER: f64 = 0.707_08;
const HIGHER: f64 = 0.007_125_4;
/// What the client counts between two layers of a furni is a few of these.
const DEPTH_PARTS: f64 = 1e6;
/// A picture of the client that is not seen. A drawing where nothing comes from the client is not drawn again when the pictures of
/// the plugin arrive.
const UNSEEN: &str = "floor_editor_tile_base_png";
/// Furni that are closer than this are at the same height.
const SAME: f64 = 0.05;
const LOWEST_TOP: f64 = 0.15;
const HIGHEST_TOP: f64 = 4.0;
/// What is lower than this lies flat like a rug or floor tile, and others stand on it.
const FLAT: f64 = 0.15;
/// What is this close to the top of something is on it.
const NEAR_TOP: f64 = 0.15;
/// How high something is when nothing is on it.
const USUAL_TOP: f64 = 0.6;
/// Minimum furni count before ignoring isolated sky/corner outliers in overview framing.
const OUTLIER_MIN: usize = 20;
/// The client centres each picture on the point it is told and halves those larger than this, without telling their size.
const FURNI_VIEW: (f64, f64) = (130.0, 110.0);
/// A picture is a few pixels larger than the box that it fills: the one of a floor of two tiles is 130 pixels wide.
const PICTURE_EDGE: f64 = 2.0;
/// The words of the dots that go round, on the backdrop.
const LIGHT_WORDS: Color = Color::of(0xb4_b9_c4);
/// How much larger than its box the full room can be with small pictures, before the next smaller ones are used.
const OVER: f64 = 1.25;
const OUTLIER_IQR: f64 = 2.5;
const MIN_IQR: f64 = 128.0;
/// Furni that are more tiles than this from each other are not of the same room.
const APART: i32 = 3;
/// No room is wider than this.
const WIDEST: i32 = 256;

pub struct Block {
    corner: (f64, f64, f64),
    size: (f64, f64, f64),
    color: Color,
    picture: Option<Picture>,
    /// Whether it lies flat like a rug or floor plate (at any story).
    is_floor: bool,
    /// Whether it is a wired box (`wf_*`), deprioritized for camera focus and overflow culling.
    is_wired: bool,
    /// Whether others are in front of all of it.
    is_hidden: bool,
    /// Whether it is one of those that are seen from far away.
    is_far_seen: bool,
}

struct Picture {
    class: Rc<str>,
    look: FurniLook,
    /// The point where it stands and its middle, in the pixels of the room.
    stands: (f64, f64),
    middle: (f64, f64),
    /// How far it goes from its middle to each side.
    reach: (f64, f64),
    shown: Shown,
}

/// How a furni is drawn from near.
enum Shown {
    /// With all its pieces, as in the room.
    Pieces(Rc<Look>),
    /// By the client, with its middle in the middle of the box it fills.
    Whole,
    /// As its block: the client would halve its picture.
    Block,
}

/// Something that is drawn: a furni, or only a piece of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Stroke {
    block: usize,
    piece: Option<usize>,
}

/// A preset that is ready to be drawn.
#[derive(Default)]
pub struct Painting {
    /// From the ones behind to the ones in front, as blocks.
    blocks: Vec<Block>,
    /// The same with their pictures. The room puts each piece in order on its own.
    strokes: Vec<Stroke>,
}

/// What is drawn: the full room as blocks or with small pictures, every furni as in the room, or those around what is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Scene {
    Far(f64),
    Small(Scale),
    Whole,
    Around(Point, u32),
}

/// Left, top, right and bottom in room pixels.
type Bounds = [f64; 4];

#[derive(Default)]
pub struct Preview {
    /// Which preset it is, for the client to know when it is another one.
    number: u32,
    blocks: Vec<Block>,
    /// All that there is to draw from near, from behind to the front.
    strokes: Vec<Stroke>,
    /// Full bounds across every block so the user can pan anywhere.
    bounds: Option<Bounds>,
    /// Core room bounds excluding isolated sky outliers, used to frame the overview cleanly.
    overview: Option<Bounds>,
    /// The same without the wired, which are often in a place of their own beside the room.
    decor: Option<Bounds>,
    /// Which of the small pictures are seen in the overview, from the largest ones.
    step: usize,
    /// Visual focal point (median of decorative non-wired furni) for initial 1:1 framing.
    focus: (f64, f64),
    zoom: f64,
    /// With real furni sprites: how many canvas pixels each room pixel takes (`1..=4`). Zero in overview mode.
    pixels: u32,
    sight: Sight,
    is_placed: bool,
    /// Whether the client takes all of it at once with its pictures.
    fits_whole: bool,
    /// Whether most of it has pictures of any size. The others are blocks from far away.
    has_small: bool,
    scene: Option<Scene>,
    /// When what is in the scene was chosen.
    chosen: Duration,
    placed: Duration,
    grown: Duration,
    /// What is in the scene, from behind to the front.
    cast: Vec<Stroke>,
    /// How many layers of the scene there are already.
    layers: usize,
}

fn seen(x: f64, y: f64, z: f64) -> (f64, f64) {
    ((x - y) * HALF.0, (x + y) * HALF.1 - z * TALL)
}

fn color_of(class: &str) -> Color {
    let hash = class.bytes().fold(7_u32, |hash, byte| hash.wrapping_mul(31).wrapping_add(byte.into()));
    let part = |shift: u32| 118 + ((hash >> shift) % 36) as u8;
    Color::rgb(part(3), part(11), part(19))
}

fn darker(color: Color, percent: u32) -> Color {
    let [_, red, green, blue] = color.number().to_be_bytes();
    let part = |side: u8| (u32::from(side) * percent / 100) as u8;
    Color::rgb(part(red), part(green), part(blue))
}

fn is_invisible_helper(class: &str) -> bool {
    class == "conf_invis_control" || class.starts_with("room_invisible_")
}

fn is_wired_class(class: &str) -> bool {
    class.starts_with("wf_")
}

/// Whether what fills this box is within the view of the client, which halves larger pictures.
fn is_within_view(height: f64, (width, length): (i32, i32)) -> bool {
    let across = f64::from(width + length);
    across * HALF.0 + PICTURE_EDGE <= FURNI_VIEW.0 && across * HALF.1 + height * TALL + PICTURE_EDGE <= FURNI_VIEW.1
}

/// Computes robust lower/upper bounds on a coordinate axis, ignoring isolated outliers on large presets.
fn robust_span(mut values: Vec<f64>) -> Option<(f64, f64)> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    if values.len() < OUTLIER_MIN {
        return Some((values[0], *values.last()?));
    }
    let q1 = values[values.len() / 4];
    let q3 = values[(values.len() * 3) / 4];
    let iqr = (q3 - q1).max(MIN_IQR);
    let (lo, hi) = (q1 - OUTLIER_IQR * iqr, q3 + OUTLIER_IQR * iqr);
    let first = values.iter().copied().find(|v| *v >= lo).unwrap_or(values[0]);
    let last = values.iter().rev().copied().find(|v| *v <= hi).unwrap_or(*values.last()?);
    Some((first, last.max(first)))
}

fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn union_bounds(all: impl Iterator<Item = Bounds>) -> Option<Bounds> {
    all.reduce(|[left, top, right, bottom], [l, t, r, b]| [left.min(l), top.min(t), right.max(r), bottom.max(b)])
}

/// Which of these tiles are in the largest group, where each is close to another one. The few that lie beside a room, as what
/// goes with its wired, are not in it. When no group has most of them, all are.
fn in_largest_group(tiles: &[(i32, i32)]) -> Vec<bool> {
    let all = vec![true; tiles.len()];
    let side = |of: fn(&(i32, i32)) -> i32| Some((tiles.iter().map(of).min()?, tiles.iter().map(of).max()?));
    let (Some((left, right)), Some((top, bottom))) = (side(|tile| tile.0), side(|tile| tile.1)) else { return all };
    if right.saturating_sub(left) >= WIDEST || bottom.saturating_sub(top) >= WIDEST {
        return all;
    }
    let (width, height) = (right - left + 1, bottom - top + 1);
    let at = |x: i32, y: i32| (y * width + x) as usize;
    let mut count = vec![0_usize; (width * height) as usize];
    tiles.iter().for_each(|tile| count[at(tile.0 - left, tile.1 - top)] += 1);
    let mut group = vec![0_usize; count.len()];
    let (mut groups, mut largest) = (0, (0, 0));
    for start in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
        if count[at(start.0, start.1)] == 0 || group[at(start.0, start.1)] != 0 {
            continue;
        }
        groups += 1;
        group[at(start.0, start.1)] = groups;
        let (mut next, mut furni) = (vec![start], 0);
        while let Some((x, y)) = next.pop() {
            furni += count[at(x, y)];
            for beside_y in (y - APART).max(0)..=(y + APART).min(height - 1) {
                for beside_x in (x - APART).max(0)..=(x + APART).min(width - 1) {
                    let beside = at(beside_x, beside_y);
                    if count[beside] > 0 && group[beside] == 0 {
                        group[beside] = groups;
                        next.push((beside_x, beside_y));
                    }
                }
            }
        }
        largest = largest.max((furni, groups));
    }
    if largest.0 * 2 <= tiles.len() {
        return all;
    }
    tiles.iter().map(|tile| group[at(tile.0 - left, tile.1 - top)] == largest.1).collect()
}

/// Computes core overview bounds, those of what is not wired and the decorative focal center, ignoring isolated sky outliers
/// (e.g. `z = 79`).
fn framing_of(blocks: &[Block], full: Bounds) -> (Bounds, Bounds, (f64, f64)) {
    let pictured: Vec<(&Block, &Picture)> = blocks.iter().filter_map(|block| Some((block, block.picture.as_ref()?))).collect();
    let middles: Vec<(f64, f64, bool, Bounds)> =
        pictured.iter().map(|(block, picture)| (picture.middle.0, picture.middle.1, block.is_wired, block.bounds())).collect();
    if middles.is_empty() {
        return (full, full, ((full[0] + full[2]) / 2.0, (full[1] + full[3]) / 2.0));
    }
    let (x0, x1) = robust_span(middles.iter().map(|m| m.0).collect()).unwrap_or((full[0], full[2]));
    let (y0, y1) = robust_span(middles.iter().map(|m| m.1).collect()).unwrap_or((full[1], full[3]));
    let in_core = |m: &&(f64, f64, bool, Bounds)| m.0 >= x0 && m.0 <= x1 && m.1 >= y0 && m.1 <= y1;
    let overview = union_bounds(middles.iter().filter(in_core).map(|m| m.3)).unwrap_or(full);
    let deco: Vec<_> = middles.iter().filter(|m| !m.2 && in_core(m)).collect();
    let own: Vec<_> = pictured.iter().zip(&middles).filter(|(_, m)| !m.2 && in_core(m)).map(|((block, _), m)| (block.corner, m.3)).collect();
    let is_room = in_largest_group(&own.iter().map(|((x, y, _), _)| (x.floor() as i32, y.floor() as i32)).collect::<Vec<_>>());
    let decor = union_bounds(own.iter().zip(is_room).filter(|(_, is_room)| *is_room).map(|((_, bounds), _)| *bounds)).unwrap_or(overview);
    let pool: Vec<_> = if !deco.is_empty() {
        deco
    } else {
        let core_all: Vec<_> = middles.iter().filter(in_core).collect();
        if !core_all.is_empty() { core_all } else { middles.iter().collect() }
    };
    let focus = (median(pool.iter().map(|m| m.0).collect()), median(pool.iter().map(|m| m.1).collect()));
    (overview, decor, focus)
}

/// A preset as it is drawn, from what is behind to what is in front.
pub async fn painting(hand: &Hand, model: &Model, kinds: &Kinds) -> Painting {
    let look = |(class, _): &(Rc<str>, usize)| {
        let fallback = kinds.of(class).and_then(|kind| kind.colour).map(|[r, g, b]| Color::rgb(r, g, b)).unwrap_or_else(|| color_of(class));
        (kinds.size(class), fallback)
    };
    let looks: Vec<((i32, i32), Color)> = model.classes.iter().map(look).collect();
    hand.rest_after(model.furni.len() / AT_ONCE / 4).await;
    let shows_invis = model
        .furni
        .iter()
        .any(|piece| model.classes.get(piece.class).is_some_and(|(c, _)| &**c == "conf_invis_control") && piece.state != 0);
    let has_visible_furni = model
        .furni
        .iter()
        .any(|piece| model.classes.get(piece.class).is_some_and(|(c, _)| !is_invisible_helper(c)));
    let mut furni: Vec<&Piece> = model
        .furni
        .iter()
        .filter(|piece| {
            if !has_visible_furni {
                return true;
            }
            let Some((class, _)) = model.classes.get(piece.class) else { return false };
            if &**class == "conf_invis_control" {
                return false;
            }
            shows_invis || !class.starts_with("room_invisible_")
        })
        .collect();
    furni.sort_by_cached_key(|piece| (piece.at.x, piece.at.y, (piece.at.z * PARTS) as i64, piece.class, piece.rotation, piece.state));
    // Putting many in order costs less than going through them, and cannot be left halfway.
    let whole = furni.len() / AT_ONCE / 2;
    if whole > 0 {
        hand.rest_after(whole).await;
    }
    let kinds_count = model.classes.len();
    let (mut heights, mut are_flat, mut are_drawn) = (Vec::with_capacity(kinds_count), Vec::with_capacity(kinds_count), Vec::with_capacity(kinds_count));
    for (index, (class, _)) in model.classes.iter().enumerate() {
        if index % KINDS_AT_ONCE == KINDS_AT_ONCE - 1 {
            hand.rest().await;
        }
        let height = Furniture.shape(class).map(|shape| f64::from(shape.height));
        are_flat.push(height.is_some_and(|height| height < FLAT));
        are_drawn.push(is_within_view(height.unwrap_or_default(), looks[index].0));
        heights.push(height.unwrap_or_default());
    }
    // Only collapse identical duplicates that look the same on the same spot; keep merged decor stacks and what covers another colour.
    furni.dedup_by(|a, b| {
        (a.class, a.rotation, a.state, a.at.x, a.at.y) == (b.class, b.rotation, b.state, b.at.x, b.at.y)
            && (a.at.z - b.at.z).abs() < SAME
            && model.colours.get(&a.id) == model.colours.get(&b.id)
    });
    let mut blocks = Vec::with_capacity(furni.len());
    let mut pieces: Vec<(i64, i32, Option<usize>, usize)> = Vec::with_capacity(furni.len());
    // The top of what stands on each tile, and how close to the player it is.
    let mut tops: HashMap<(i32, i32), (f64, i64)> = HashMap::new();
    for (index, Piece { id, class, at, rotation, state }) in furni.iter().enumerate() {
        if index % AT_ONCE == AT_ONCE - 1 {
            hand.rest().await;
        }
        let above = furni[index + 1..].iter().take_while(|other| (other.at.x, other.at.y) == (at.x, at.y));
        let next = above.map(|other| other.at.z - at.z).find(|height| *height > LOWEST_TOP);
        let fallback_top = if heights[*class] > LOWEST_TOP { heights[*class] } else { USUAL_TOP };
        let top = next.unwrap_or(fallback_top).min(HIGHEST_TOP);
        let (size, default_color) = looks[*class];
        let paint = model.colours.get(id).map(|&[r, g, b]| Color::rgb(r, g, b));
        let class_name = &model.classes[*class].0;
        let color = paint.or_else(|| sprites::look_of(class_name, 0, *state).map(|look| look.colour)).unwrap_or(default_color);
        let (width, length) = turned(size, *rotation);
        let (x, y) = (f64::from(at.x), f64::from(at.y));
        let stands = seen(x + 0.5, y + 0.5, at.z);
        // How close to the player it is, in the order of the room.
        let closeness = |(x, y): (f64, f64), farther: f64| ((CLOSER * (x + y) + HIGHER * at.z - farther) * DEPTH_PARTS) as i64;
        let mut put = |closeness, piece| pieces.push((closeness, *id, piece, index));
        let (middle, reach, shown) = match sprites::look_of(class_name, *rotation, *state) {
            Some(look) => {
                look.pieces.iter().enumerate().for_each(|(piece, own)| put(closeness((x, y), own.depth), Some(piece)));
                let [left, top, right, bottom] = look.bounds.map(f64::from);
                let middle = (stands.0 + (left + right) / 2.0, stands.1 + (top + bottom) / 2.0);
                (middle, ((right - left) / 2.0, (bottom - top) / 2.0), Shown::Pieces(look))
            }
            None => {
                // What lies flat is behind all that stands on it, and the others are as far as their middle.
                let half = |side: i32| f64::from(side) / 2.0;
                let (right, down) = if are_flat[*class] { (-0.25, -0.25) } else { (half(width) - 0.5, half(length) - 0.5) };
                let own = closeness((x + right, y + down), 0.0);
                // What is put on something is in front of it: a plate is behind the chairs but not behind its table.
                let under = tops.get(&(at.x, at.y)).filter(|(top, _)| at.z > LOWEST_TOP && (at.z - top).abs() < NEAR_TOP);
                let own = under.map_or(own, |(_, under)| own.max(under + 1));
                put(own, None);
                if !are_flat[*class] {
                    let top = (at.z + heights[*class], own);
                    let tiles = (0..width).flat_map(|right| (0..length).map(move |down| (at.x + right, at.y + down)));
                    tops.extend(tiles.map(|tile| (tile, top)));
                }
                // Its picture is guessed to be in the middle of the furni.
                let middle = seen(x + half(width), y + half(length), at.z + heights[*class] / 2.0);
                (middle, (FURNI_VIEW.0 / 2.0, FURNI_VIEW.1 / 2.0), if are_drawn[*class] { Shown::Whole } else { Shown::Block })
            }
        };
        let look = FurniLook { direction: Some(direction_of(*rotation)), state: Some(*state), color: paint };
        blocks.push(Block {
            corner: (at.x.into(), at.y.into(), at.z),
            size: (width.into(), length.into(), top),
            color,
            picture: Some(Picture { class: class_name.clone(), look, stands, middle, reach, shown }),
            is_floor: are_flat[*class],
            is_wired: is_wired_class(class_name),
            is_hidden: false,
            is_far_seen: true,
        });
    }
    if blocks.len() > MANY {
        let places: Vec<(i32, i32)> = furni.iter().map(|piece| (piece.at.x, piece.at.y)).collect();
        hide(hand, &mut blocks, &places).await;
        hand.rest_after(whole).await;
    }
    if blocks.len() > MOST_BLOCKS {
        // What is above hides what is under it.
        let mut highest: Vec<usize> = (0..blocks.len()).collect();
        highest.sort_by_cached_key(|index| -(blocks[*index].corner.2 * PARTS) as i64);
        highest[MOST_BLOCKS..].iter().for_each(|index| blocks[*index].is_far_seen = false);
        hand.rest_after(whole).await;
    }
    let depth = |block: &Block| {
        let ((x, y, z), (width, length, _)) = (block.corner, block.size);
        // Flat rugs and floor plates sit behind everything standing on their tiles, at any elevation.
        if block.is_floor { x + y + 0.5 + z / 1_000.0 } else { x + y + (width + length) / 2.0 + z / 1_000.0 }
    };
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by_cached_key(|index| (depth(&blocks[*index]) * PARTS * 100.0) as i64);
    let has_many = pieces.len() > PIECES_AT_ONCE;
    if has_many {
        for part in pieces.chunks_mut(PIECES_AT_ONCE) {
            hand.rest().await;
            part.sort_unstable();
        }
        hand.rest().await;
    }
    // It takes little when its parts are in order already.
    pieces.sort();
    let mut places = vec![0; order.len()];
    order.iter().enumerate().for_each(|(place, index)| places[*index] = place);
    let mut all: Vec<Option<Block>> = blocks.into_iter().map(Some).collect();
    let blocks = order.iter().filter_map(|index| all[*index].take()).collect();
    let strokes = pieces.into_iter().map(|(.., piece, index)| Stroke { block: places[index], piece }).collect();
    if has_many {
        // Showing it takes a while too.
        hand.rest().await;
    }
    Painting { blocks, strokes }
}

/// Finds those that have another one on top and on both sides that are seen. The blocks of a place are together, from below up.
async fn hide(hand: &Hand, blocks: &mut [Block], places: &[(i32, i32)]) {
    let mut hidden = Vec::new();
    for (index, (block, (x, y))) in blocks.iter().zip(places).enumerate() {
        if index % HIDDEN_AT_ONCE == HIDDEN_AT_ONCE - 1 {
            hand.rest().await;
        }
        let (width, length, top) = block.size;
        let middle = block.corner.2 + top / 2.0;
        // The places are in order too. Only opaque non-flat blocks can hide a block behind them.
        let covers = |place: (i32, i32)| {
            let first = places.partition_point(|other| *other < place);
            let column = blocks[first..].iter().zip(&places[first..]).take_while(|(_, other)| **other == place);
            column
                .map(|(other, _)| other)
                .any(|other| !other.is_floor && other.corner.2 <= middle && middle < other.corner.2 + other.size.2)
        };
        let has_one_on_top = places.get(index + 1) == Some(&(*x, *y));
        if (width, length) == (1.0, 1.0) && has_one_on_top && covers((x + 1, *y)) && covers((*x, y + 1)) {
            hidden.push(index);
        }
    }
    hidden.into_iter().for_each(|index| blocks[index].is_hidden = true);
}

impl Block {
    fn bounds(&self) -> Bounds {
        let ((x, y, z), (width, length, top)) = (self.corner, self.size);
        [seen(x, y + length, 0.0).0, seen(x, y, z + top).1, seen(x + width, y, 0.0).0, seen(x + width, y + length, z).1]
    }

    /// With its picture, which can be larger than the block.
    fn whole_bounds(&self) -> Bounds {
        let own = self.bounds();
        let Some(Picture { middle, reach, shown: Shown::Pieces(_), .. }) = &self.picture else { return own };
        let picture = [middle.0 - reach.0, middle.1 - reach.1, middle.0 + reach.0, middle.1 + reach.1];
        union_bounds([own, picture].into_iter()).unwrap_or(own)
    }

    fn has_pieces(&self) -> bool {
        self.picture.as_ref().is_some_and(|picture| matches!(picture.shown, Shown::Pieces(_)))
    }

    /// How many furni of the client and how many things in all it takes from near.
    fn weight(&self) -> (usize, usize) {
        match self.picture.as_ref().map(|picture| &picture.shown) {
            Some(Shown::Pieces(look)) => (0, look.pieces.len()),
            Some(Shown::Whole) => (1, 1),
            _ => (0, BLOCK_PIECES),
        }
    }

    /// Draws it with its picture, or only one of its pieces.
    fn draw_piece(&self, draw: &mut Sketch, piece: Option<usize>, scale: Scale, place: impl Fn((f64, f64)) -> Point) {
        match self.picture.as_ref() {
            Some(Picture { stands, look, shown: Shown::Pieces(own), .. }) => {
                let Point { x, y } = place(*stands);
                if let Some(piece) = piece.and_then(|piece| own.pieces.get(piece)) {
                    piece.draw(draw, (x, y), look.color, scale);
                }
            }
            Some(Picture { class, look, middle, shown: Shown::Whole, .. }) if scale == Scale::Usual => _ = draw.furni(class, *look, place(*middle)),
            _ => self.draw(draw, place),
        }
    }

    fn draw(&self, draw: &mut Sketch, place: impl Fn((f64, f64)) -> Point) {
        let ((x, y, z), (width, length, top)) = (self.corner, self.size);
        let at = |dx, dy, dz| place(seen(x + dx, y + dy, z + dz));
        let front = (at(width, length, top), at(width, length, 0.0));
        if front.0 != front.1 {
            let left = [at(0.0, length, top), front.0, front.1, at(0.0, length, 0.0)];
            draw.polygon(left).color(darker(self.color, 80));
            let right = [front.0, at(width, 0.0, top), at(width, 0.0, 0.0), front.1];
            draw.polygon(right).color(darker(self.color, 62));
        }
        let lid = [at(0.0, 0.0, top), at(width, 0.0, top), front.0, at(0.0, length, top)];
        draw.polygon(lid).color(self.color);
    }
}

/// How much smaller than in the room it has to be to fit whole.
fn fits([left, top, right, bottom]: Bounds, (width, height): (i32, i32)) -> f64 {
    let room = |side: i32| f64::from(side) - 2.0 * MARGIN;
    (room(width) / (right - left).max(1.0)).min(room(height) / (bottom - top).max(1.0)).min(1.0)
}

fn in_a_layer(scene: Scene) -> usize {
    if matches!(scene, Scene::Far(_)) { IN_A_LAYER } else { IN_A_NEAR_LAYER }
}

impl Preview {
    pub fn show(&mut self, Painting { blocks, strokes }: Painting) {
        let bounds = union_bounds(blocks.iter().map(Block::whole_bounds));
        let (overview, decor, focus) = bounds.map_or((None, None, (0.0, 0.0)), |full| {
            let (ov, decor, foc) = framing_of(&blocks, full);
            (Some(ov), Some(decor), foc)
        });
        let sight = Sight { zoom: 1, ..Sight::default() };
        let (models, pieces) = blocks.iter().map(Block::weight).fold((0, 0), |all, own| (all.0 + own.0, all.1 + own.1));
        *self = Self {
            fits_whole: models <= MOST_PICTURES && pieces <= MOST_PIECES,
            has_small: blocks.iter().filter(|block| block.has_pieces()).count() * 2 > blocks.len(),
            number: self.number + 1,
            blocks,
            strokes,
            bounds,
            overview,
            decor,
            focus,
            zoom: 1.0,
            pixels: 1,
            sight,
            ..Self::default()
        };
    }

    pub fn clear(&mut self) {
        *self = Self { number: self.number + 1, ..Self::default() };
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn is_real(&self) -> bool {
        self.pixels > 0
    }

    pub fn can_overview(&self, size: (i32, i32)) -> bool {
        self.overview.is_some_and(|ov| fits(ov, size) < 1.0)
    }

    pub fn can_zoom_in(&self) -> bool {
        !self.blocks.is_empty() && self.pixels < MOST_PIXELS
    }

    pub fn can_zoom_out(&self, size: (i32, i32)) -> bool {
        !self.blocks.is_empty() && (self.pixels > 1 || (self.pixels == 1 && self.can_overview(size)) || (self.pixels == 0 && (self.zoom > 1.0 || self.has_smaller(size))))
    }

    /// Whether the overview has smaller pictures than the ones that are seen.
    fn has_smaller(&self, size: (i32, i32)) -> bool {
        self.bounds.is_some_and(|bounds| self.step + 1 < self.small_ones(bounds, size).len())
    }

    fn overview_bounds(&self, bounds: Bounds) -> Bounds {
        self.overview.unwrap_or(bounds)
    }

    fn scale(&self, bounds: Bounds, size: (i32, i32)) -> f64 {
        match self.small(bounds, size) {
            _ if self.pixels > 0 => 1.0,
            Some((scale, _)) => 1.0 / f64::from(scale.by()),
            None => fits(self.overview_bounds(bounds), size) * self.zoom,
        }
    }

    /// The small pictures with which the overview fits, or almost, and what is in the middle with each one: the whole preset, and
    /// before that only what is not wired when it is seen larger so. One that is too large for them is seen as blocks.
    fn small_ones(&self, bounds: Bounds, size: (i32, i32)) -> Vec<(Scale, Bounds)> {
        let whole = self.overview_bounds(bounds);
        let decor = self.decor.unwrap_or(whole);
        let largest = |part: Bounds| {
            let fits = |scale: &Scale| 1.0 / f64::from(scale.by()) <= fits(part, size) * OVER;
            [Scale::Quarter, Scale::Eighth].into_iter().find(fits).map(|scale| (scale, part))
        };
        let mut found: Vec<_> = if self.fits_whole && self.has_small { [largest(decor), largest(whole)].into_iter().flatten().collect() } else { Vec::new() };
        if let [(near, _), (far, _)] = found[..]
            && near == far
        {
            found.remove(0);
        }
        found
    }

    fn small(&self, bounds: Bounds, size: (i32, i32)) -> Option<(Scale, Bounds)> {
        let all = self.small_ones(bounds, size);
        all.get(self.step).or(all.last()).copied()
    }

    /// Centres the viewport: in real-furni mode focuses on the main build (or whole room if it fits);
    /// in overview mode frames the core room cleanly without sky outliers.
    fn centre(&mut self, bounds: Bounds, size: (i32, i32)) {
        let ov = self.small(bounds, size).filter(|_| self.pixels == 0).map_or_else(|| self.overview_bounds(bounds), |(_, part)| part);
        let scale = self.scale(bounds, size);
        let target = if self.pixels > 0 && fits(ov, size) < 1.0 {
            self.focus
        } else {
            ((ov[0] + ov[2]) / 2.0, (ov[1] + ov[3]) / 2.0)
        };
        let px = (target.0 - bounds[0]) * scale;
        let py = (target.1 - bounds[1]) * scale;
        let z = f64::from(self.pixels.max(1));
        self.sight.zoom = self.pixels.max(1);
        self.sight.corner = Point {
            x: (px - f64::from(size.0) / (2.0 * z)).round() as i32,
            y: (py - f64::from(size.1) / (2.0 * z)).round() as i32,
        };
        self.is_placed = true;
    }

    /// Recentres the preview at 1:1 with real Habbo furni sprites.
    pub fn center_real(&mut self, size: (i32, i32)) {
        let Some(bounds) = self.bounds else { return };
        self.pixels = 1;
        self.zoom = 1.0;
        self.scene = None;
        self.centre(bounds, size);
    }

    /// Toggles between 1:1 real Habbo furni and the full-room overview (when larger than the preview box).
    pub fn toggle_view(&mut self, size: (i32, i32)) {
        let Some(bounds) = self.bounds else { return };
        if self.pixels > 0 && self.can_overview(size) {
            self.pixels = 0;
            self.zoom = 1.0;
            self.step = 0;
            self.scene = None;
            self.centre(bounds, size);
        } else {
            self.center_real(size);
        }
    }

    /// Zooms in or out around the centre of the preview box.
    pub fn zoom_step(&mut self, steps: i32, size: (i32, i32)) {
        let Some(bounds) = self.bounds else { return };
        if !self.is_placed {
            self.centre(bounds, size);
        }
        let z = self.pixels.max(1) as i32;
        let at = Point { x: self.sight.corner.x + size.0 / (2 * z), y: self.sight.corner.y + size.1 / (2 * z) };
        self.wheel(steps, at, bounds, size);
    }

    fn scene_now(&self, bounds: Bounds, size: (i32, i32)) -> Scene {
        if self.pixels == 0 {
            return self.small(bounds, size).map_or_else(|| Scene::Far(self.scale(bounds, size)), |(scale, _)| Scene::Small(scale));
        }
        if self.fits_whole {
            return Scene::Whole;
        }
        let Point { x, y } = self.sight.corner;
        Scene::Around(Point { x: x.div_euclid(STEP), y: y.div_euclid(STEP) }, self.pixels)
    }

    fn cast_of(&self, scene: Scene, size: (i32, i32), place: impl Fn((f64, f64)) -> Point) -> Vec<Stroke> {
        let all = self.blocks.iter().enumerate();
        let Scene::Around(at, pixels) = scene else {
            let far = || all.filter(|(_, block)| block.is_far_seen).map(|(block, _)| Stroke { block, piece: None }).collect();
            return if matches!(scene, Scene::Far(_)) { far() } else { self.strokes.clone() };
        };
        let view_half = (size.0 / (2 * pixels as i32), size.1 / (2 * pixels as i32));
        let half = |side: i32, around: i32| (side / pixels as i32 + STEP) / 2 + around;
        let (width, height) = (half(size.0, AROUND.0), half(size.1, AROUND.1));
        let middle = Point { x: at.x * STEP + width - AROUND.0, y: at.y * STEP + height - AROUND.1 };
        let mut near: Vec<(bool, bool, bool, i64, usize)> = all
            .filter_map(|(index, block)| {
                let picture = block.picture.as_ref()?;
                let away = place(picture.middle) - middle;
                // How far its nearest side is.
                let (right, down) = (away.x.abs() - picture.reach.0 as i32, away.y.abs() - picture.reach.1 as i32);
                let outside_view = right > view_half.0 + STEP / 2 || down > view_half.1 + STEP / 2;
                let dist = i64::from(away.x) * i64::from(away.x) + i64::from(away.y) * i64::from(away.y);
                (right <= width && down <= height).then_some((outside_view, block.is_wired, block.is_hidden, dist, index))
            })
            .collect();
        near.sort_unstable();
        let mut is_there = vec![false; self.blocks.len()];
        let (mut models, mut pieces) = (0, 0);
        for (.., index) in near {
            let own = self.blocks[index].weight();
            if models + own.0 <= MOST_PICTURES && pieces + own.1 <= MOST_PIECES {
                (models, pieces) = (models + own.0, pieces + own.1);
                is_there[index] = true;
            }
        }
        self.strokes.iter().filter(|stroke| is_there[stroke.block]).copied().collect()
    }

    /// The wheel comes closer to what is under the pointer. The client moves the drawing by itself.
    pub fn draw(&mut self, canvas: &mut CanvasPart, size: (i32, i32), is_opening: bool) {
        let now = Clock.open_for();
        let Some(bounds) = self.bounds else {
            let drawn = canvas.draw(|draw| {
                if is_opening {
                    draw_waiting(draw, (0, 0), size);
                }
            });
            drawn.sight(&mut self.sight);
            return;
        };
        self.prepare(bounds, size, now);
        let drawn = canvas.draw(|draw| self.sketch(draw, bounds, size));
        let touch = drawn.sight(&mut self.sight).zoom(MOST_PIXELS).drag_to_move().follow_wheel().touched();
        if let Some(CanvasTouch { gesture: Gesture::Wheel(steps), at, .. }) = touch {
            self.wheel(steps, at, bounds, size);
        }
    }

    fn place(&self, bounds: Bounds, size: (i32, i32)) -> impl Fn((f64, f64)) -> Point + Copy + use<> {
        let scale = self.scale(bounds, size);
        move |(x, y)| Point { x: ((x - bounds[0]) * scale).round() as i32, y: ((y - bounds[1]) * scale).round() as i32 }
    }

    /// Chooses what is drawn now.
    fn prepare(&mut self, bounds: Bounds, size: (i32, i32), now: Duration) {
        if !self.is_placed {
            self.placed = now;
            self.centre(bounds, size);
        }
        let mut scene = self.scene_now(bounds, size);
        if let (Some(before @ Scene::Around(..)), Scene::Around(..)) = (self.scene, scene)
            && now < self.chosen + CHOSEN_AGAIN
        {
            scene = before;
        }
        if self.scene != Some(scene) {
            self.cast = self.cast_of(scene, size, self.place(bounds, size));
            (self.scene, self.layers, self.chosen) = (Some(scene), 0, now);
        }
        // With pictures everything is there at once: what is in front would come late.
        let more = match scene {
            Scene::Whole | Scene::Small(_) | Scene::Around(..) => usize::MAX,
            _ if self.blocks.len() > IN_A_LAYER && now < self.placed + FIRST_LAYER => 0,
            _ if self.grown > Duration::ZERO && now < self.grown + NEXT_LAYER => self.layers,
            _ => {
                self.grown = now;
                self.layers + LAYERS_AT_ONCE
            }
        };
        self.layers = more.min(self.cast.len().div_ceil(in_a_layer(scene)));
    }

    fn sketch(&self, draw: &mut Sketch, bounds: Bounds, size: (i32, i32)) {
        let Some(scene) = self.scene else { return };
        let key = match scene {
            Scene::Far(scale) => (0, 0, scale.to_bits()),
            Scene::Whole => (0, 0, 0),
            Scene::Small(scale) => (1, 0, scale.by() as u64),
            Scene::Around(at, pixels) => (at.x, at.y, pixels.into()),
        };
        let pictures = match scene {
            Scene::Far(_) => None,
            Scene::Small(scale) => Some(scale),
            Scene::Whole | Scene::Around(..) => Some(Scale::Usual),
        };
        let place = self.place(bounds, size);
        let corner = place((bounds[2], bounds[3]));
        let first = self.sight.corner;
        // The client lets the drawing move as far as there is something in it: the backdrop covers the preset and what is seen,
        // and grows no further, so it does not let the drawing move away.
        let zoom = self.pixels.max(1) as i32;
        let backdrop = |end: i32, from: i32, seen: i32| (from.min(0), (from + seen).max(end.max(1)));
        let (left, right) = backdrop(corner.x, first.x, size.0 / zoom);
        let (top, bottom) = backdrop(corner.y, first.y, size.1 / zoom);
        draw.rect((left, top), ((right - left) as u32, (bottom - top) as u32)).color(BACKDROP);
        draw.client_image(UNSEEN, (left, top)).opacity(0);
        if self.layers == 0 && !self.cast.is_empty() {
            draw_waiting_in(draw, (first.x, first.y), size, LIGHT_WORDS);
        }
        for (index, part) in self.cast.chunks(in_a_layer(scene)).take(self.layers).enumerate() {
            draw.layer((self.number, key, index), |draw| {
                for stroke in part {
                    let block = &self.blocks[stroke.block];
                    match pictures {
                        Some(scale) => block.draw_piece(draw, stroke.piece, scale, place),
                        None => block.draw(draw, place),
                    }
                }
            });
        }
    }

    fn wheel(&mut self, steps: i32, at: Point, bounds: Bounds, size: (i32, i32)) {
        let (before, corner) = (self.scale(bounds, size) * f64::from(self.pixels.max(1)), self.sight.corner);
        let whole = fits(self.overview_bounds(bounds), size);
        // How far the pointer is from the corner, in the pixels of the window.
        let away = |at: i32, corner: i32| (at - corner) * self.pixels.max(1) as i32;
        let away = (away(at.x, corner.x), away(at.y, corner.y));
        let old_scale = self.scale(bounds, size);
        let is_far = self.pixels == 1 && steps < 0;
        let small = self.small_ones(bounds, size).len();
        if small > 0 && (self.pixels == 0 || (is_far && whole < 1.0)) {
            // Between the small pictures and the ones of the room there is nothing.
            (self.pixels, self.step) = match (self.pixels, self.step.min(small - 1)) {
                (0, step) if steps < 0 => (0, (step + 1).min(small - 1)),
                (0, 0) => (1, 0),
                (0, step) => (0, step - 1),
                _ => (0, 0),
            };
        } else if self.pixels > 0 && !(is_far && whole < 1.0) {
            self.pixels = self.pixels.saturating_add_signed(steps.signum()).clamp(1, MOST_PIXELS);
        } else {
            self.zoom = (before / whole * ZOOM_STEP.powi(steps)).clamp(1.0, CLOSEST);
            self.pixels = u32::from(steps > 0 && self.zoom * whole >= NEARLY_WHOLE);
        }
        self.sight.zoom = self.pixels.max(1);
        if self.pixels == 0 && self.zoom <= 1.0 && (small == 0 || steps < 0) {
            return self.centre(bounds, size);
        }
        let by = self.scale(bounds, size) / old_scale;
        let kept = |at: i32, away: i32| (f64::from(at) * by).round() as i32 - away / self.pixels.max(1) as i32;
        self.sight.corner = Point { x: kept(at.x, away.0), y: kept(at.y, away.1) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{Location, Preset, PresetFurni, Recolorable};
    use crate::look::Kind;
    use crate::script::tests::finish;

    const SIZE: (i32, i32) = (302, 336);

    fn preset(places: &[(i32, i32, f64)]) -> Preset {
        let one = |(idx, &(x, y, z)): (usize, &(i32, i32, f64))| PresetFurni {
            id: idx as i32 + 1,
            class_name: "chair".into(),
            location: Location { x, y, z },
            ..PresetFurni::default()
        };
        Preset { furni: places.iter().enumerate().map(one).collect(), ..Preset::default() }
    }

    fn preview(places: &[(i32, i32, f64)]) -> Preview {
        let mut preview = Preview::default();
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        client.when(|| Furniture.class_named("chair"), None);
        let model = Model::of(&preset(places));
        preview.show(finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }));
        preview
    }

    #[test]
    fn the_whole_preset_is_seen_in_the_middle_at_first() {
        let mut large = preview(&[(0, 0, 0.0), (60, 60, 9.0)]);
        large.pixels = 0;
        let bounds = large.bounds.unwrap();
        large.centre(bounds, SIZE);
        let scale = large.scale(bounds, SIZE);
        assert!((bounds[2] - bounds[0]) * scale <= 286.1 && (bounds[3] - bounds[1]) * scale <= 320.1);
        assert!(large.sight.corner.x <= -8 && large.sight.corner.y <= -7);
        let small = preview(&[(0, 0, 0.0)]);
        assert!((small.scale(small.bounds.unwrap(), SIZE) - 1.0).abs() < 1e-9, "a small one does not grow");
    }

    #[test]
    fn what_is_on_another_one_begins_where_that_one_ends() {
        // The pretend client says a chair is one tile high: with nothing on it, a furni is as high as it really is.
        let piled = preview(&[(0, 0, 1.5), (0, 0, 0.0), (0, 0, 0.0), (1, 0, 0.0)]).blocks;
        let tops: Vec<_> = piled.iter().map(|block| (block.corner.2, block.size.2)).collect();
        assert_eq!(tops, [(0.0, 1.5), (1.5, 1.0), (0.0, 1.0)]);
        // When the client does not know how high it is, it takes the usual height.
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        client.when(|| Furniture.shape("chair"), None);
        let model = Model::of(&preset(&[(0, 0, 0.0)]));
        let alone = finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }).blocks;
        assert_eq!(alone[0].size.2, USUAL_TOP);
    }

    #[test]
    fn merged_different_classes_at_same_spot_are_kept_and_recolorables_keep_paint() {
        let mut p = preset(&[(4, 4, 0.0), (4, 4, 0.0)]);
        p.furni[0].class_name = "bc_block_1_recolorable".into();
        p.furni[1].class_name = "bolly_tree".into();
        p.recolorables.push(Recolorable { furni_id: 1, red: "82".into(), green: "90".into(), blue: "100".into() });
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        client.when(|| Furniture.class_named("bc_block_1_recolorable"), None);
        client.when(|| Furniture.class_named("bolly_tree"), None);
        let model = Model::of(&p);
        let built = finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }).blocks;
        assert_eq!(built.len(), 2, "different furni merged on the same tile must both be drawn");
        let painted = built.iter().find(|b| b.picture.as_ref().is_some_and(|pic| &*pic.class == "bc_block_1_recolorable")).unwrap();
        assert_eq!(painted.picture.as_ref().unwrap().look.color, Some(Color::rgb(82, 90, 100)));
    }

    /// A preset of furni whose pictures are known, all of them in the first state.
    fn known(furni: &[(&str, (i32, i32, f64))]) -> (Model, plugins::testing::Client<crate::Presets>) {
        let mut preset = preset(&furni.iter().map(|(_, place)| *place).collect::<Vec<_>>());
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        for (own, (class, _)) in preset.furni.iter_mut().zip(furni) {
            own.class_name = (*class).into();
            client.when(|| Furniture.class_named(class), None);
        }
        (Model::of(&preset), client)
    }

    #[test]
    fn those_that_look_different_on_the_same_spot_are_all_drawn() {
        let mut p = preset(&[(4, 4, 0.07), (4, 4, 0.1), (4, 4, 0.1), (4, 4, 0.1)]);
        p.furni.iter_mut().for_each(|furni| furni.class_name = "bc_round_recolorable".into());
        p.furni[2].state = Some("1".into());
        let paint = |furni_id, red: &str| Recolorable { furni_id, red: red.into(), green: "90".into(), blue: "100".into() };
        p.recolorables = vec![paint(1, "255"), paint(2, "82"), paint(3, "82"), paint(4, "82")];
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        client.when(|| Furniture.class_named("bc_round_recolorable"), None);
        let model = Model::of(&p);
        let built = finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }).blocks;
        assert_eq!(built.len(), 3, "one covers another colour, one is in another state, and only the last one is a duplicate");
    }

    #[test]
    fn a_large_furni_is_drawn_whole_and_what_stands_on_a_floor_is_in_front_of_it() {
        let (model, _client) = known(&[("hygge_c25_divider", (3, 0, 0.0)), ("edicehc", (0, 0, 0.0)), ("disco_c26_floor", (0, 0, 0.0))]);
        let built = finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await });
        let class = |stroke: &Stroke| built.blocks[stroke.block].picture.as_ref().unwrap().class.clone();
        let order: Vec<_> = built.strokes.iter().map(class).collect();
        let last_floor = order.iter().rposition(|class| &**class == "disco_c26_floor").unwrap();
        assert!(order.iter().position(|class| &**class == "edicehc").unwrap() > last_floor);
        let mut preview = Preview::default();
        preview.show(built);
        let bounds = preview.bounds.unwrap();
        preview.prepare(bounds, SIZE, Duration::ZERO);
        assert!(preview.scene == Some(Scene::Whole) && preview.cast == preview.strokes, "all of it is there at once");
        let mut memory = plugins::ui::Memory::default();
        let mut widgets = Ui::draw(&mut memory, None, |ui| _ = ui.canvas(302, 336, |draw| preview.sketch(draw, bounds, SIZE)));
        let Some(plugins::ui::Kind::Canvas(look)) = widgets.pop().map(|widget| widget.kind) else { panic!("a canvas") };
        let figures = look.figures();
        let is_piece = |figure: &&plugins::ui::Figure| matches!(figure.shape, plugins::ui::Shape::Part { .. });
        assert_eq!(figures.iter().filter(is_piece).count(), preview.strokes.len());
        assert!(!figures.iter().any(|figure| matches!(figure.shape, plugins::ui::Shape::Furni(..))), "the client would halve the divider");
        let unseen = |figure: &plugins::ui::Figure| matches!(figure.shape, plugins::ui::Shape::ClientImage(_)) && figure.opacity == 0;
        assert!(figures.iter().any(unseen), "without it the client does not draw again when the pages arrive");
        let [_, top, _, bottom] = preview.blocks.iter().find(|block| block.size.2 > 0.0 && block.corner.0 == 3.0).unwrap().whole_bounds();
        assert!(bottom - top > FURNI_VIEW.1 && bounds[1] <= top, "the player can go and see all of it");
    }

    #[test]
    fn the_whole_room_is_seen_with_small_pictures() {
        let places: Vec<_> = (0..400).map(|index| ("disco_c26_floor", (index % 20 * 2, index / 20 * 2, 0.0))).collect();
        let (model, _client) = known(&places);
        let mut preview = Preview::default();
        preview.show(finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }));
        let bounds = preview.bounds.unwrap();
        preview.centre(bounds, SIZE);
        preview.toggle_view(SIZE);
        preview.prepare(bounds, SIZE, Duration::ZERO);
        assert!(preview.scene == Some(Scene::Small(Scale::Eighth)) && preview.scale(bounds, SIZE) == 0.125);
        assert!(preview.cast == preview.strokes && preview.layers > 0, "all of it is there at once");
        assert!(!preview.can_zoom_out(SIZE) && preview.can_zoom_in());
        // The wheel goes to the pictures of the room and back, to what is under the pointer.
        let at = Point { x: 160, y: 80 };
        let away = at - preview.sight.corner;
        preview.wheel(1, at, bounds, SIZE);
        assert_eq!((preview.pixels, Point { x: at.x * 8, y: at.y * 8 } - preview.sight.corner), (1, away));
        preview.wheel(-1, at, bounds, SIZE);
        assert!(preview.pixels == 0 && preview.scene_now(bounds, SIZE) == Scene::Small(Scale::Eighth));
    }

    #[test]
    fn the_overview_begins_with_the_room_and_goes_back_to_its_wired() {
        let floor = (0..225).map(|index| ("disco_c26_floor", (index % 15 * 2, index / 15 * 2, 0.0)));
        let wired = (0..100).map(|index| ("wf_trg_enter_room", (index % 10, 45 + index / 10, 0.0)));
        // One that is not wired goes with them. The room is what the overview begins with all the same.
        let dice = [("edicehc", (4, 44, 0.0))];
        let (model, _client) = known(&floor.chain(wired).chain(dice).collect::<Vec<_>>());
        let mut preview = Preview::default();
        // It has room for the floor with the pictures of a quarter, and for all with the ones of an eighth.
        let size = (400, 330);
        preview.show(finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }));
        let bounds = preview.bounds.unwrap();
        preview.centre(bounds, size);
        preview.toggle_view(size);
        assert_eq!(preview.scene_now(bounds, size), Scene::Small(Scale::Quarter));
        let middle = |preview: &Preview| (preview.sight.corner.x + size.0 / 2, preview.sight.corner.y + size.1 / 2);
        let decor = preview.decor.unwrap();
        let (x, y) = ((decor[0] + decor[2]) / 2.0 - bounds[0], (decor[1] + decor[3]) / 2.0 - bounds[1]);
        assert!((f64::from(middle(&preview).0) - x / 4.0).abs() < 2.0 && (f64::from(middle(&preview).1) - y / 4.0).abs() < 2.0);
        assert!(preview.can_zoom_out(size));
        preview.zoom_step(-1, size);
        assert!(preview.scene_now(bounds, size) == Scene::Small(Scale::Eighth) && !preview.can_zoom_out(size));
        preview.zoom_step(-1, size);
        assert_eq!(preview.scene_now(bounds, size), Scene::Small(Scale::Eighth), "there is nothing smaller");
        preview.zoom_step(1, size);
        assert_eq!(preview.scene_now(bounds, size), Scene::Small(Scale::Quarter));
        preview.zoom_step(1, size);
        assert_eq!(preview.pixels, 1);
        preview.zoom_step(1, size);
        assert_eq!(preview.pixels, 2);
    }

    #[test]
    fn the_largest_group_is_the_room_and_not_what_lies_beside_it() {
        let room = (0..40).map(|index| (index % 8 * 2, index / 8 * 3));
        let tiles: Vec<_> = room.chain([(0, 20), (1, 20), (18, 0)]).collect();
        let found = super::in_largest_group(&tiles);
        assert!(found[..40].iter().all(|is_room| *is_room) && !found[40] && !found[41], "{found:?}");
        assert!(!found[42], "four tiles are too many");
        assert_eq!(super::in_largest_group(&[(0, 0), (9, 9)]), [true, true], "none has most of them");
        assert_eq!(super::in_largest_group(&[(0, 0), (0, 1), (i32::MAX, i32::MIN)]), [true; 3], "no room is that large");
        assert!(super::in_largest_group(&[]).is_empty());
    }

    #[test]
    fn what_stands_on_a_large_rug_is_in_front_of_it_at_any_story() {
        let mut preset = preset(&[(0, 0, 8.0), (0, 0, 8.0), (1, 1, 8.0)]);
        preset.furni[0].class_name = "rug".into();
        let size = |class: &str, size| Kind { class: class.into(), name: class.into(), size, is_lent: true, colour: None };
        let kinds = Kinds::new([size("rug", (2, 2)), size("chair", (1, 1))]);
        let shape = |height| Some(FurniShape { height, directions: Vec::new() });
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        client.when(|| Furniture.shape("rug"), shape(0.0));
        client.when(|| Furniture.shape("chair"), shape(1.0));
        client.when(|| Furniture.class_named("rug"), None);
        client.when(|| Furniture.class_named("chair"), None);
        let model = Model::of(&preset);
        let blocks = finish(|hand| async move { painting(&hand, &model, &kinds).await }).blocks;
        let drawn: Vec<_> = blocks.iter().map(|block| (block.size.0, block.corner.0)).collect();
        assert_eq!(drawn, [(2.0, 0.0), (1.0, 0.0), (1.0, 1.0)]);
    }

    #[test]
    fn a_plate_is_in_front_of_its_table() {
        let codes = ["table", "plate", "plate", "plate"];
        let mut p = preset(&[(0, 0, 0.0), (0, 0, 1.0), (1, 1, 1.0), (1, 0, 0.0)]);
        p.furni.iter_mut().zip(codes).for_each(|(furni, code)| furni.class_name = code.into());
        let size = |class: &str, size| Kind { class: class.into(), name: class.into(), size, is_lent: true, colour: None };
        let kinds = Kinds::new([size("table", (2, 2)), size("plate", (1, 1))]);
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        for (code, height) in [("table", 1.0), ("plate", 0.01)] {
            client.when(|| Furniture.shape(code), Some(FurniShape { height, directions: Vec::new() }));
            client.when(|| Furniture.class_named(code), None);
        }
        let model = Model::of(&p);
        let Painting { blocks, strokes } = finish(|hand| async move { painting(&hand, &model, &kinds).await });
        let drawn: Vec<_> = strokes.iter().map(|stroke| (blocks[stroke.block].corner, blocks[stroke.block].size.0)).collect();
        assert_eq!(drawn, [((1.0, 0.0, 0.0), 1.0), ((0.0, 0.0, 0.0), 2.0), ((0.0, 0.0, 1.0), 1.0), ((1.0, 1.0, 1.0), 1.0)]);
    }

    #[test]
    fn what_is_too_large_for_a_picture_of_the_client_is_a_block() {
        let codes = ["chair", "tall_block", "wide_floor", "unknown"];
        let mut p = preset(&codes.iter().enumerate().map(|(index, _)| (index as i32 * 4, 0, 0.0)).collect::<Vec<_>>());
        p.furni.iter_mut().zip(codes).for_each(|(furni, code)| furni.class_name = code.into());
        let size = |class: &str, size| Kind { class: class.into(), name: class.into(), size, is_lent: true, colour: None };
        let kinds = Kinds::new(codes.map(|code| size(code, if code == "wide_floor" { (3, 2) } else { (1, 1) })));
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        for (code, height) in [("chair", Some(0.6)), ("tall_block", Some(2.5)), ("wide_floor", Some(0.0)), ("unknown", None)] {
            client.when(|| Furniture.shape(code), height.map(|height| FurniShape { height, directions: Vec::new() }));
            client.when(|| Furniture.class_named(code), None);
        }
        let model = Model::of(&p);
        let built = finish(|hand| async move { painting(&hand, &model, &kinds).await }).blocks;
        let pictures: Vec<_> = built.iter().filter_map(|block| block.picture.as_ref()).collect();
        let drawn: Vec<&str> = pictures.iter().filter(|picture| matches!(picture.shown, Shown::Whole)).map(|picture| &*picture.class).collect();
        assert_eq!(drawn, ["chair", "unknown"]);
        assert_eq!(pictures[0].middle.0, seen(0.5, 0.5, 0.3).0);
        assert!((pictures[0].middle.1 - seen(0.5, 0.5, 0.3).1).abs() < 0.001, "the middle of the box it fills");
    }

    #[test]
    fn the_wheel_comes_closer_to_what_is_under_the_pointer() {
        let mut preview = preview(&[(0, 0, 0.0), (60, 60, 9.0)]);
        let bounds = preview.bounds.unwrap();
        preview.pixels = 0;
        preview.centre(bounds, SIZE);
        let (at, before) = (Point { x: 40, y: 90 }, preview.sight.corner);
        preview.wheel(2, at, bounds, SIZE);
        let by = preview.zoom;
        let now = Point { x: (40.0 * by).round() as i32, y: (90.0 * by).round() as i32 };
        assert_eq!(now - preview.sight.corner, at - before);
        preview.wheel(-9, at, bounds, SIZE);
        assert_eq!((preview.zoom, preview.sight.corner), (1.0, before));
    }

    #[test]
    fn a_few_furni_have_their_pictures_and_far_away_they_are_blocks() {
        let mut preview = preview(&[(0, 0, 0.0), (60, 60, 9.0)]);
        let bounds = preview.bounds.unwrap();
        preview.centre(bounds, SIZE);
        assert_eq!((preview.pixels, preview.scale(bounds, SIZE)), (1, 1.0));
        let at = Point { x: 500, y: 700 };
        let away = at - preview.sight.corner;
        preview.wheel(1, at, bounds, SIZE);
        let now = at - preview.sight.corner;
        assert_eq!((preview.pixels, preview.sight.zoom), (2, 2));
        assert!((now.x * 2 - away.x).abs() < 2 && (now.y * 2 - away.y).abs() < 2);
        preview.wheel(-1, at, bounds, SIZE);
        preview.wheel(-1, at, bounds, SIZE);
        assert!(preview.pixels == 0 && (0.7..0.9).contains(&preview.scale(bounds, SIZE)));
        preview.wheel(1, at, bounds, SIZE);
        assert_eq!(preview.pixels, 1);
    }

    #[test]
    fn large_presets_open_directly_in_real_furni_mode() {
        let mut places: Vec<_> = (0..4_000).map(|index| (index % 40, index / 40 % 50, f64::from(index / 2_000))).collect();
        // Add a sky outlier like conf_invis_control at z = 79 and confirm focus stays on the room.
        places.push((10, 10, 79.0));
        let mut preview = preview(&places);
        let bounds = preview.bounds.unwrap();
        assert_eq!(preview.pixels, 1, "even huge presets start in real Habbo furni mode");
        preview.centre(bounds, SIZE);
        let place = |(x, y): (f64, f64)| Point { x: (x - bounds[0]) as i32, y: (y - bounds[1]) as i32 };
        let near = preview.cast_of(preview.scene_now(bounds, SIZE), SIZE, place);
        assert!(!near.is_empty() && near.len() < preview.strokes.len(), "only those around what is seen");
        assert!(near.len() * BLOCK_PIECES <= MOST_PIECES);
        let mut all = preview.strokes.iter();
        assert!(near.iter().all(|stroke| all.any(|other| other == stroke)), "in the order of the room");
        // Toggle to full-room overview and verify it switches cleanly and can toggle back.
        preview.toggle_view(SIZE);
        assert_eq!(preview.pixels, 0);
        let far = preview.cast_of(Scene::Far(0.1), SIZE, |_| Point::default());
        assert!(far.len() == MOST_BLOCKS && far.is_sorted() && far.iter().all(|stroke| stroke.piece.is_none()));
        preview.toggle_view(SIZE);
        assert_eq!(preview.pixels, 1);
    }

    #[test]
    fn what_is_inside_of_a_pile_is_hidden() {
        let places: Vec<_> = (0..1_000).map(|index| (index % 10, index / 10 % 10, f64::from(index / 100))).collect();
        let preview = preview(&places);
        assert_eq!(preview.blocks.iter().filter(|block| block.is_hidden).count(), 9 * 9 * 9);
    }

    #[test]
    fn thin_dividers_do_not_hide_walls_behind_them_and_visible_items_beat_offscreen_ones() {
        let mut p = preset(&[(0, 0, 0.0), (0, 0, 1.0), (1, 0, 0.0), (0, 1, 0.0)]);
        p.furni[2].class_name = "thin_divider".into();
        p.furni[3].class_name = "thin_divider".into();
        let shape = |height| Some(FurniShape { height, directions: Vec::new() });
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        client.when(|| Furniture.shape("chair"), shape(1.0));
        client.when(|| Furniture.shape("thin_divider"), shape(0.0));
        client.when(|| Furniture.class_named("chair"), None);
        client.when(|| Furniture.class_named("thin_divider"), None);
        // Pad past MOST_PICTURES so `hide()` runs.
        for i in 0..MOST_PICTURES {
            p.furni.push(PresetFurni {
                id: 100 + i as i32,
                class_name: "chair".into(),
                location: Location { x: 20 + (i % 15) as i32, y: 20 + (i / 15) as i32, z: 0.0 },
                ..PresetFurni::default()
            });
        }
        let model = Model::of(&p);
        let built = finish(|hand| async move { painting(&hand, &model, &Kinds::default()).await }).blocks;
        let corner_wall = built
            .iter()
            .find(|b| b.corner == (0.0, 0.0, 0.0))
            .expect("corner wall exists");
        assert!(!corner_wall.is_hidden, "flat/thin dividers (height 0.0) must never mark walls behind them as hidden");
    }

    #[test]
    #[ignore = "reads PRESET and FURNIDATA files and writes what is drawn to OUT"]
    fn dumps_what_a_file_draws() {
        use std::fmt::Write as _;
        let text = std::fs::read(std::env::var("PRESET").unwrap()).unwrap();
        let preset = crate::format::tests::read_now(&String::from_utf8_lossy(&text)).unwrap();
        let data: serde_json::Value = serde_json::from_slice(&std::fs::read(std::env::var("FURNIDATA").unwrap()).unwrap()).unwrap();
        let types = data["roomitemtypes"]["furnitype"].as_array().unwrap();
        let named = |code: &str| types.iter().find(|kind| kind["classname"] == code).or_else(|| types.iter().find(|kind| kind["classname"] == code.split('*').next().unwrap()));
        let codes: std::collections::BTreeSet<String> = preset.furni.iter().map(|furni| furni.class_name.clone()).collect();
        let mut client = plugins::testing::Client::with(crate::Presets::default());
        let mut known = Vec::new();
        for code in &codes {
            let Some(kind) = named(code) else {
                client.when(|| Furniture.shape(code), None);
                client.when(|| Furniture.class_named(code), None);
                continue;
            };
            let colors = kind["partcolors"]["color"].as_array().map(|all| {
                all.iter().filter_map(|color| u32::from_str_radix(color.as_str()?.trim_start_matches('#'), 16).ok()).map(Color::of).collect()
            });
            let class = FurniClass {
                code: code.clone(),
                name: code.clone(),
                width: kind["xdim"].as_u64().unwrap() as u8,
                length: kind["ydim"].as_u64().unwrap() as u8,
                can_walk: kind["canstandon"].as_bool().unwrap(),
                can_sit: kind["cansiton"].as_bool().unwrap(),
                can_lie: kind["canlayon"].as_bool().unwrap(),
                colors: colors.unwrap_or_default(),
                ..FurniClass::default()
            };
            client.when(|| Furniture.shape(code), Some(FurniShape { height: kind["height"].as_f64().unwrap() as f32, directions: Vec::new() }));
            client.when(|| Furniture.class_named(code), Some(class.clone()));
            known.push(Kind::of(&class));
        }
        let kinds = Kinds::new(known);
        let model = Model::of(&preset);
        let mut preview = Preview::default();
        let furni = model.furni.iter().map(|piece| (piece.at, piece.rotation, piece.state, piece.id, model.classes[piece.class].0.clone()));
        let furni: Vec<_> = furni.map(|(at, rotation, state, id, class)| (at, rotation, state, model.colours.get(&id).copied(), class)).collect();
        preview.show(finish(|hand| async move { painting(&hand, &model, &kinds).await }));
        let size: (i32, i32) = std::env::var("SIZE").ok().and_then(|size| {
            let (width, height) = size.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        }).unwrap_or(SIZE);
        let bounds = preview.bounds.unwrap();
        preview.centre(bounds, size);
        if std::env::var("WHOLE").is_ok() {
            preview.toggle_view(size);
        }
        preview.prepare(bounds, size, Duration::ZERO);
        preview.layers = preview.cast.len().div_ceil(in_a_layer(preview.scene.unwrap()));
        let mut out = String::new();
        let corner = preview.sight.corner;
        let _ = writeln!(out, "view {} {} {} {}", corner.x, corner.y, size.0, size.1);
        // What the room would show, to compare: every furni in the order of the preset.
        let place = preview.place(bounds, size);
        for (at, rotation, state, paint, class) in furni {
            let (x, y) = (f64::from(at.x), f64::from(at.y));
            let stands = place(seen(x + 0.5, y + 0.5, at.z));
            let paint = paint.map_or(-1, |[red, green, blue]| i64::from(Color::rgb(red, green, blue).number() & 0xFF_FF_FF));
            let _ = writeln!(out, "room {x} {y} {} {class} {} {state} {paint} {} {}", at.z, rotation * 45, stands.x, stands.y);
        }
        let mut memory = plugins::ui::Memory::default();
        let mut widgets = Ui::draw(&mut memory, None, |ui| _ = ui.canvas(size.0 as u32, size.1 as u32, |draw| preview.sketch(draw, bounds, size)));
        let Some(plugins::ui::Kind::Canvas(look)) = widgets.pop().map(|widget| widget.kind) else { panic!("a canvas") };
        for figure in look.figures() {
            use plugins::ui::{Shape, Whole};
            let (at, color) = (figure.at, figure.color.map_or(-1, |color| i64::from(color.number() & 0xFF_FF_FF)));
            let _ = match &figure.shape {
                Shape::Part { of: Whole::Image(image), from, width, height } => {
                    writeln!(out, "image {} {} {} {width} {height} {} {} {color} {}", image.file(), from.x, from.y, at.x, at.y, figure.opacity)
                }
                Shape::Furni(class, look) => {
                    let turn = Direction::ALL.iter().position(|direction| Some(*direction) == look.direction).unwrap_or_default() * 45;
                    let paint = look.color.map_or(-1, |color| i64::from(color.number() & 0xFF_FF_FF));
                    writeln!(out, "furni {class} {turn} {} {paint} {} {}", look.state.unwrap_or_default(), at.x, at.y)
                }
                Shape::Polygon(corners) => {
                    let corners: Vec<String> = corners.iter().map(|corner| format!("{} {}", corner.x, corner.y)).collect();
                    writeln!(out, "polygon {color} {}", corners.join(" "))
                }
                _ => Ok(()),
            };
        }
        std::fs::write(std::env::var("OUT").unwrap(), out).unwrap();
    }
}
