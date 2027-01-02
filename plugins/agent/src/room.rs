use std::collections::BTreeMap;

use plugins::prelude::*;

use crate::wired;

const MOST_ROOM: usize = 160;
const MOST_STOCK: usize = 160;
const MOST_LENT: usize = 100;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomPiece {
    pub code: String,
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub rotation: i32,
    pub state: i32,
    pub height: f32,
    pub width: u8,
    pub length: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stock {
    pub code: String,
    pub name: String,
    pub count: u32,
    pub width: u8,
    pub length: u8,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub width: i32,
    pub length: i32,
    pub door: Option<(i32, i32)>,
    pub room: Vec<RoomPiece>,
    pub stock: Vec<Stock>,
    pub lent: Vec<Stock>,
    pub wired: Vec<Stock>,
    pub pointed: Option<(String, String, i32, i32)>,
    pub floor: Vec<Vec<Option<u8>>>,
    pub allowed: BTreeMap<String, i32>,
    pub left_out: usize,
}

fn rotation_of(direction: Direction) -> i32 {
    Direction::ALL
        .iter()
        .position(|known| *known == direction)
        .unwrap_or(0) as i32
}

fn is_wired(code: &str) -> bool {
    code.starts_with("wf_")
}

pub fn current(send_inventory: bool, use_club: bool) -> Option<Snapshot> {
    let room = Room.info()?;
    let mut allowed: BTreeMap<String, i32> = BTreeMap::new();
    let mut pieces = Vec::new();
    let mut left_out = 0usize;
    let pointer = Pointer.tile();
    let mut pointed: Option<(String, String, i32, i32)> = None;
    for furni in Furniture.all() {
        if furni.class.on_wall || is_wired(&furni.class.code) {
            continue;
        }
        let Some(tile) = furni.tile else {
            continue;
        };
        if pointed.is_none() && pointer.is_some_and(|at| at.x == tile.x && at.y == tile.y) {
            pointed = Some((
                furni.class.code.clone(),
                furni.class.name.clone(),
                tile.x,
                tile.y,
            ));
        }
        *allowed.entry(furni.class.code.clone()).or_default() += 1;
        if pieces.len() < MOST_ROOM {
            pieces.push(RoomPiece {
                code: furni.class.code.clone(),
                name: furni.class.name.clone(),
                x: tile.x,
                y: tile.y,
                rotation: rotation_of(furni.direction),
                state: furni.state,
                height: furni.height,
                width: furni.class.width,
                length: furni.class.length,
            });
        } else {
            left_out += 1;
        }
    }
    let mut stock = Vec::new();
    let mut wired: BTreeMap<String, Stock> = BTreeMap::new();
    if send_inventory {
        for kind in Inventory.kinds() {
            if kind.class.on_wall {
                continue;
            }
            if is_wired(&kind.class.code) {
                if wired::label(&kind.class.code).is_some() {
                    *allowed.entry(kind.class.code.clone()).or_default() += kind.count as i32;
                    let entry = wired
                        .entry(kind.class.code.clone())
                        .or_insert_with(|| Stock {
                            code: kind.class.code.clone(),
                            name: kind.class.name.clone(),
                            count: 0,
                            width: kind.class.width,
                            length: kind.class.length,
                        });
                    entry.count = entry.count.saturating_add(kind.count);
                }
                continue;
            }
            *allowed.entry(kind.class.code.clone()).or_default() += kind.count as i32;
            if stock.len() < MOST_STOCK {
                stock.push(Stock {
                    code: kind.class.code.clone(),
                    name: kind.class.name.clone(),
                    count: kind.count,
                    width: kind.class.width,
                    length: kind.class.length,
                });
            } else {
                left_out += 1;
            }
        }
    }
    let mut lent = Vec::new();
    if use_club {
        for class in Inventory.search_lent("") {
            if class.on_wall || is_wired(&class.code) || !Inventory.is_lent(&class.code) {
                continue;
            }
            allowed.insert(class.code.clone(), MOST_ROOM as i32);
            lent.push(Stock {
                code: class.code,
                name: class.name,
                count: 1,
                width: class.width,
                length: class.length,
            });
            if lent.len() >= MOST_LENT {
                break;
            }
        }
    }
    let mut floor: Vec<Vec<Option<u8>>> = Vec::new();
    if room.width > 0 && room.length > 0 && room.width <= 64 && room.length <= 64 {
        let heights: BTreeMap<(i32, i32), u8> = Room
            .tiles()
            .into_iter()
            .filter_map(|tile| {
                let height = Room.floor_height(tile)?;
                Some(((tile.x, tile.y), height.round().clamp(0.0, 32.0) as u8))
            })
            .collect();
        for y in 0..room.length {
            let mut row = Vec::with_capacity(room.width as usize);
            for x in 0..room.width {
                row.push(heights.get(&(x, y)).copied());
            }
            floor.push(row);
        }
    }
    if use_club {
        for &(code, label) in wired::SUPPORTED {
            if !Inventory.is_lent(code) {
                continue;
            }
            allowed.insert(code.to_owned(), MOST_ROOM as i32);
            wired.insert(
                code.to_owned(),
                Stock {
                    code: code.to_owned(),
                    name: label.to_owned(),
                    count: MOST_ROOM as u32,
                    width: 1,
                    length: 1,
                },
            );
        }
    }
    Some(Snapshot {
        width: room.width,
        length: room.length,
        door: room.door.map(|door| (door.x, door.y)),
        room: pieces,
        stock,
        lent,
        wired: wired.into_values().collect(),
        pointed,
        floor,
        allowed,
        left_out,
    })
}
