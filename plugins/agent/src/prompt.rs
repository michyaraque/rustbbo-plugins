use serde::{Deserialize, Serialize};

use crate::furni_db;
use crate::room::Snapshot;

const GUIDE: &str = include_str!("guide.md");
const DESIGN: &str = include_str!("design.md");
const FURNI: &str = include_str!("furni.md");
const HISTORY: &str = include_str!("history.md");
const WIRED: &str = include_str!("wired.md");
const WIRED_DIAGNOSIS: &str = include_str!("wired-diagnosis.md");
const PLUGINS: &str = include_str!("plugins.md");

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

pub fn instructions_for(request: &str) -> String {
    let words = request.to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|term| words.split(|c: char| !c.is_alphanumeric()).any(|word| word == *term));
    let mut parts = vec![GUIDE, PLUGINS];
    if has(&["design", "room", "rooms", "sala", "salas", "habitación", "habitacion", "bar", "café", "cafe", "garden", "jardín", "jardin", "bedroom", "dormitorio", "build", "construye", "construir", "furni", "furniture", "mueble", "muebles", "floor", "suelo", "pared", "wall", "blueprint", "plano", "layout", "another", "idea", "different", "change", "changes", "edit", "move", "cambia", "cambiar", "modificar", "cambio", "otro", "otra", "diferente", "mover", "rustic", "rústico", "rustico", "moderno", "pirata", "cozy", "cosy", "acogedor"]) {
        parts.extend([DESIGN, FURNI]);
    }
    let diagnosing_wired = has(&[
        "debug", "debugging", "depurar", "depuración", "depuracion", "diagram", "diagrama", "map", "mapa", "trace", "trazar", "inspect", "inspeccionar", "circuit", "circuito",
    ]);
    if diagnosing_wired {
        parts.push(WIRED_DIAGNOSIS);
    } else if has(&["wired", "cableado", "trigger", "triggers", "condition", "conditions", "condición", "condicion", "efecto", "effects", "lógica", "logica", "logic", "contador", "timer", "temporizador"]) {
        parts.push(WIRED);
    }
    if has(&["history", "historia", "origin", "origen", "when", "cuándo", "cuando", "released", "salió", "salio", "appear", "apareció", "aparecio"]) {
        parts.push(HISTORY);
    }
    parts.join("\n\n")
}

pub fn user_content(words: &str, snapshot: &Snapshot) -> String {
    let codes = snapshot
        .room
        .iter()
        .map(|piece| piece.code.as_str())
        .chain(snapshot.stock.iter().map(|item| item.code.as_str()))
        .chain(snapshot.lent.iter().map(|item| item.code.as_str()))
        .chain(snapshot.wired.iter().map(|item| item.code.as_str()))
        .chain(snapshot.pointed.iter().map(|(code, _, _, _)| code.as_str()));
    let notes = furni_db::notes(codes);
    let note = |code: &str| {
        notes
            .get(code)
            .map(|note| format!(" | {note}"))
            .unwrap_or_default()
    };
    let mut text = String::new();
    if snapshot.width > 0 && snapshot.length > 0 {
        text.push_str(&format!(
            "Room size: {} x {} tiles (x from 0 to {}, y from 0 to {}).\n",
            snapshot.width,
            snapshot.length,
            snapshot.width - 1,
            snapshot.length - 1
        ));
    } else {
        text.push_str("No room is open. Do not propose a layout until the player enters a room.\n");
    }
    if let Some((x, y)) = snapshot.door {
        text.push_str(&format!("Door tile: ({x}, {y}). Keep it free.\n"));
    }
    if let Some((code, name, x, y)) = &snapshot.pointed {
        text.push_str(&format!(
            "Furniture under the pointer: {code} | {name} at ({x}, {y}). Use it when the player says \"this\" or \"the one I point at\".\n"
        ));
        if let Some(entry) = furni_db::find(code) {
            text.push_str(&format!(
                "Details of the piece under the pointer: {}\n",
                entry.detail()
            ));
        }
    }
    if !snapshot.floor.is_empty() {
        let rows = serde_json::to_string(&snapshot.floor).unwrap_or_default();
        text.push_str(&format!(
            "Current floor plan (rows from y=0 back to front, each row is x=0 to width-1; values are heights 0-32 or null where there is no floor):\n{rows}\n"
        ));
    }
    text.push_str(&format!("\nRequest:\n{words}\n\n"));
    text.push_str("Furniture in the room (can be moved):\n");
    if snapshot.room.is_empty() {
        text.push_str("- none\n");
    }
    for piece in &snapshot.room {
        text.push_str(&format!(
            "- {} | {} | at ({}, {}) | z {:.2} | rotation {} | size {}x{}{}\n",
            piece.code,
            piece.name,
            piece.x,
            piece.y,
            piece.height,
            piece.rotation,
            piece.width,
            piece.length,
            note(&piece.code)
        ));
    }
    if !snapshot.stock.is_empty() {
        text.push_str("\nInventory (owned):\n");
        for item in &snapshot.stock {
            text.push_str(&format!(
                "- {} | {} | count {} | size {}x{}{}\n",
                item.code,
                item.name,
                item.count,
                item.width,
                item.length,
                note(&item.code)
            ));
        }
    } else {
        text.push_str("\nInventory: not shared. Use only the furniture listed in the room.\n");
    }
    if !snapshot.lent.is_empty() {
        text.push_str("\nBuilders Club (can be borrowed here, no limit):\n");
        for item in &snapshot.lent {
            text.push_str(&format!(
                "- {} | {} | size {}x{}{}\n",
                item.code,
                item.name,
                item.width,
                item.length,
                note(&item.code)
            ));
        }
    }
    if !snapshot.wired.is_empty() {
        text.push_str("\nWired boxes available (code | name | up to how many you can place):\n");
        for item in &snapshot.wired {
            text.push_str(&format!(
                "- {} | {} | up to {}{}\n",
                item.code,
                item.name,
                item.count,
                note(&item.code)
            ));
        }
    }
    if snapshot.left_out > 0 {
        text.push_str(&format!(
            "\n{} more kinds or pieces were left out of this list.\n",
            snapshot.left_out
        ));
    }
    text
}
