//! What is not furni: the floorplan, the settings of the room and its group, the special furni (hidden areas, chests and
//! links), and the values of the variables of the furni.

use std::collections::{BTreeMap, HashMap};

use super::Plan;
use super::builder::Builder;
use crate::accents::repaired;
use crate::look::RoomLook;
use crate::progress::Stage;
use crate::room_copy::DoorInfo;
use crate::script::{Hand, Order, Weight, Wish};
use crate::special::{NO_LINK_NETWORK, SpecialData};
use crate::turning::Turn;
use crate::variables::resolve_variable_value;

const FLOOR_PATIENCE_MS: f64 = 20_000.0;
const FLOOR_POLL_MS: f64 = 250.0;
const FLOOR_VERIFY_MS: f64 = 5_000.0;
const RELOAD_SETTLE_MS: f64 = 1_200.0;
const RELOAD_READY_MS: f64 = 1_500.0;
const SETTINGS_PATIENCE_MS: f64 = 5_000.0;
const LIVE_SETTINGS_PATIENCE_MS: f64 = 1_500.0;
const GROUP_PACE_MS: f64 = 700.0;
const SPECIAL_PACE_MS: f64 = 350.0;
const SPECIAL_PATIENCE_MS: f64 = 3_000.0;
const VARIABLES_PATIENCE_MS: f64 = 5_000.0;
const HOLDERS_VERIFY_MS: f64 = 1_200.0;
const FURNI_VAR_PASSES: usize = 4;
const FURNI_TARGET: i32 = 0;
/// What the hotel answers when the settings of a link are saved.
const LINK_SAVED: i32 = 0;

/// Applies the preset's saved floorplan before placing furni (owner only, full-room unrotated presets at 0, 0).
/// Tolerates an expected hotel-triggered room reload of the same room while waiting for confirmation.
pub async fn apply_floorplan(hand: &Hand, plan: &Plan) -> bool {
    if !plan.apply_floorplan {
        return false;
    }
    let Some(layout) = &plan.preset.room_layout else { return false };
    if !layout.full_room {
        return false;
    }
    if plan.turn != Turn::None {
        hand.note(Weight::Line, "Floorplan skipped: rotated presets do not change the floorplan.");
        return false;
    }
    if plan.root != (0, 0) {
        hand.note(
            Weight::Line,
            format!("Floorplan skipped: preset is shifted to {}, {} (applies only at 0, 0).", plan.root.0, plan.root.1),
        );
        return false;
    }
    if !plan.is_owner {
        hand.note(Weight::Trouble, "Floorplan skipped: only the room owner can change the floorplan.");
        return false;
    }
    if layout.normalized_map().is_none() {
        hand.note(Weight::Trouble, "Floorplan skipped: the saved floorplan is invalid.");
        return false;
    }
    if layout.same_live_layout(&plan.live) {
        hand.note(Weight::Line, "The room already has this floorplan.");
        return false;
    }
    hand.say("Applying the floorplan");
    hand.note(Weight::Title, "Applying the saved floorplan");
    let fallback_door = plan.live.door.unwrap_or(DoorInfo { x: 0, y: 0, dir: 2 });
    hand.heard(|heard| {
        heard.floor_map = None;
        heard.room_reloaded = false;
    });
    hand.send(Order::ExpectRoomReload(Some(plan.room_id)));
    hand.send(Order::UpdateFloor { layout: layout.clone(), fallback_door });
    let outcome = hand
        .hear(FLOOR_PATIENCE_MS, |heard| {
            if let Some(map) = heard.floor_map.take()
                && layout.same_map(&map)
            {
                return Some(true);
            }
            if heard.room_reloaded {
                return Some(false);
            }
            None
        })
        .await;
    let applied = match outcome {
        Some(true) => {
            // If the hotel reloads the room right after sending FloorHeightMap, wait for Objects to settle.
            let reloaded = hand.hear(RELOAD_SETTLE_MS, |heard| heard.room_reloaded.then_some(())).await.is_some();
            if reloaded {
                hand.sleep(RELOAD_READY_MS).await;
            }
            true
        }
        Some(false) => {
            // Room reloaded into the same room; wait briefly for the matching FloorHeightMap and Objects.
            let _ = hand
                .hear(SETTINGS_PATIENCE_MS, |heard| heard.floor_map.take().filter(|map| layout.same_map(map)))
                .await;
            hand.sleep(RELOAD_READY_MS).await;
            true
        }
        None => false,
    };
    hand.send(Order::ExpectRoomReload(None));
    if applied {
        hand.note(Weight::Detail, "Floorplan applied.");
        true
    } else {
        hand.note(Weight::Trouble, "The hotel did not confirm the new floorplan (clear blocking furni if any).");
        false
    }
}

/// Reads the live floor from the client, polling up to 5 s after a floorplan update so `Eyes::floor()`
/// never hands back stale tiles from before `UpdateFloorProperties`.
pub async fn fresh_floor(hand: &Hand, plan: &Plan, applied_floorplan: bool) -> RoomLook {
    let expected = if applied_floorplan {
        plan.preset.room_layout.as_ref().filter(|layout| layout.full_room)
    } else {
        None
    };
    let end = hand.now() + FLOOR_VERIFY_MS;
    loop {
        let floor = hand.look_with(Wish::Floor).await;
        let Some(layout) = expected else {
            return floor;
        };
        if layout.matches_look(&floor) || hand.now() >= end {
            return floor;
        }
        hand.sleep(FLOOR_POLL_MS).await;
    }
}

/// Queries `GetGuestRoom` when the plugin did not see the room entry packet, so group copy and wired group remapping still work.
pub async fn ensure_target_group(hand: &Hand, plan: &mut Plan) {
    if plan.target_group_id.is_some_and(|id| id > 0) || plan.room_id <= 0 {
        return;
    }
    if plan.preset.group.is_none() && plan.preset.source_group_id.is_none() {
        return;
    }
    hand.heard(|heard| heard.guest_room = None);
    hand.send(Order::AskGuestRoom(plan.room_id));
    if let Some(snap) = hand.hear(LIVE_SETTINGS_PATIENCE_MS, |heard| heard.guest_room.take()).await
        && snap.room_id == plan.room_id
    {
        plan.target_group_id = snap.group_id.filter(|id| *id > 0);
    }
}

/// Applies saved room settings and existing room group settings (owner only, never creates a group).
/// Partial snapshots (captured without owner rights) are merged onto live `RoomSettingsData`,
/// and password-protected presets never open the target room (falling back to Doorbell or current restricted mode).
pub async fn apply_room_settings_and_group(hand: &Hand, plan: &Plan) -> (bool, bool) {
    if !plan.apply_room_settings {
        return (false, false);
    }
    if !plan.is_owner {
        hand.note(Weight::Trouble, "Room settings and group skipped: only the room owner can edit them.");
        return (false, false);
    }
    let mut settings_ok = false;
    if let Some(settings) = &plan.preset.room_settings {
        hand.say("Applying room settings");
        hand.note(Weight::Title, "Applying room settings");
        let need_live = settings.partial || settings.door_mode == 2;
        let live = if need_live && plan.room_id > 0 {
            hand.heard(|heard| heard.room_settings = None);
            hand.send(Order::AskRoomSettings(plan.room_id));
            hand.hear(LIVE_SETTINGS_PATIENCE_MS, |heard| heard.room_settings.take().map(|(_, s)| s)).await
        } else {
            None
        };
        let to_send = if settings.partial {
            match live {
                Some(ref current) => Some(settings.merged_onto(current)),
                None => {
                    hand.note(
                        Weight::Trouble,
                        "Room settings skipped: could not read current room settings to merge partial preset.",
                    );
                    None
                }
            }
        } else {
            Some(settings.clone())
        };
        if let Some(mut final_settings) = to_send {
            if final_settings.door_mode == 2 {
                // Never open a password-protected room to everyone: preserve Doorbell/Invisible or set Doorbell (1).
                let safe_door = live
                    .as_ref()
                    .map(|current| current.door_mode)
                    .filter(|mode| matches!(mode, 1 | 3))
                    .unwrap_or(1);
                final_settings.door_mode = safe_door;
                hand.note(
                    Weight::Trouble,
                    "The saved room used a password: passwords are not exported, so the door was set to Doorbell.",
                );
            }
            hand.heard(|heard| heard.room_settings_saved = None);
            hand.send(Order::SaveRoomSettings { room_id: plan.room_id, settings: final_settings });
            match hand.hear(SETTINGS_PATIENCE_MS, |heard| heard.room_settings_saved.take()).await {
                Some(Ok(())) => {
                    settings_ok = true;
                    hand.note(Weight::Detail, "Room settings saved.");
                }
                Some(Err(why)) => hand.note(Weight::Trouble, format!("The hotel refused room settings: {why}")),
                None => hand.note(Weight::Trouble, "No answer when saving room settings."),
            }
            hand.sleep(GROUP_PACE_MS).await;
        }
    }

    let mut group_ok = false;
    if let Some(group) = &plan.preset.group {
        if let Some(group_id) = plan.target_group_id.filter(|id| *id > 0) {
            hand.say("Applying group settings");
            hand.note(Weight::Title, format!("Updating existing room group ({group_id})"));
            hand.heard(|heard| heard.guild_edit_failed = None);
            if !group.name.is_empty() {
                hand.send(Order::UpdateGuildIdentity {
                    group_id,
                    name: group.name.clone(),
                    description: group.description.clone(),
                });
                hand.sleep(GROUP_PACE_MS).await;
            }
            if !group.partial && (group.color1 > 0 || group.color2 > 0) {
                hand.send(Order::UpdateGuildColors { group_id, color1: group.color1, color2: group.color2 });
                hand.sleep(GROUP_PACE_MS).await;
            }
            let badge = group.badge_ints();
            if !badge.is_empty() {
                hand.send(Order::UpdateGuildBadge { group_id, badge });
                hand.sleep(GROUP_PACE_MS).await;
            }
            if !group.partial {
                hand.send(Order::UpdateGuildSettings { group_id, group_type: group.group_type, rights: group.rights });
                hand.sleep(GROUP_PACE_MS).await;
            }
            if let Some(code) = hand.heard(|heard| heard.guild_edit_failed.take()) {
                hand.note(Weight::Trouble, format!("The hotel refused a group update (code {code})."));
            } else {
                group_ok = true;
                hand.note(Weight::Detail, "Group settings updated.");
            }
        } else {
            hand.note(Weight::Line, "Group skipped: this room has no existing group (groups are never created automatically).");
        }
    }
    (settings_ok, group_ok)
}

/// Applies only the preset's saved floorplan (when enabled), room settings, and existing group (`:dsettings`).
pub async fn apply_params_only(hand: Hand, mut plan: Plan) -> Result<super::Report, String> {
    let applied_floorplan = apply_floorplan(&hand, &plan).await;
    ensure_target_group(&hand, &mut plan).await;
    let (applied_settings, applied_group) = apply_room_settings_and_group(&hand, &plan).await;
    Ok(super::Report { applied_floorplan, applied_settings, applied_group, ..super::Report::default() })
}

impl Builder {
    /// Sets up the special furni (`area_hide`, `chest`, `link`).
    pub async fn apply_specials(&mut self) {
        let specials = self.plan.preset.specials.clone();
        if specials.is_empty() {
            return;
        }
        self.note(Weight::Title, format!("Configuring {} special furni", specials.len()));
        let mut applied = 0;
        for (index, entry) in specials.iter().enumerate() {
            let Some(&live_id) = self.real.get(&entry.furni_id) else { continue };
            self.hand.say(format!("Configuring specials: {} of {}", index + 1, specials.len()));
            let variables = self.counts.furni_vars_applied;
            self.hand.go(Stage::Rest, variables + index + 1, variables + specials.len());
            match &entry.data {
                SpecialData::AreaHide(spec) => {
                    self.note(Weight::Line, format!("Configuring Area Hide ({live_id})"));
                    // As G-Presets does: toggle OFF first if currently ON,
                    // then send `SetAreaHideData`, then toggle ON if `spec.on` is true.
                    self.refresh_one(live_id).await;
                    let currently_on = self
                        .plan
                        .live
                        .area_hides
                        .iter()
                        .find(|a| a.furni_id == live_id)
                        .map(|a| a.on)
                        .or_else(|| self.plan.live.area_hide_data.get(&live_id).map(|a| a.on))
                        .unwrap_or_else(|| self.seen(live_id).and_then(|f| f.state).unwrap_or(0) != 0);
                    if currently_on {
                        self.hand.send(Order::Use(live_id));
                        self.hand.sleep(SPECIAL_PACE_MS).await;
                    }
                    self.hand.send(Order::SetAreaHide { id: live_id, spec: spec.clone(), root: self.plan.root });
                    self.hand.sleep(SPECIAL_PACE_MS).await;
                    if spec.on {
                        self.hand.send(Order::Use(live_id));
                        self.hand.sleep(SPECIAL_PACE_MS).await;
                    }
                    applied += 1;
                }
                SpecialData::Chest(spec) => {
                    self.note(Weight::Line, format!("Configuring chest ({live_id})"));
                    if spec.has_preferences() {
                        for _ in 0..2 {
                            self.hand.heard(|heard| heard.chest_saved = None);
                            self.hand.send(Order::SetChestPreferences { id: live_id, spec: spec.clone() });
                            if self.hand.hear(SPECIAL_PATIENCE_MS, |heard| heard.chest_saved.take()).await.is_some() {
                                break;
                            }
                        }
                        self.hand.sleep(SPECIAL_PACE_MS).await;
                    }
                    if spec.has_options() {
                        self.hand.send(Order::SetChestOptions { id: live_id, spec: spec.clone() });
                        self.hand.sleep(SPECIAL_PACE_MS).await;
                    }
                    applied += 1;
                }
                SpecialData::Link(spec) => {
                    if self.apply_one_link(live_id, spec).await {
                        applied += 1;
                    }
                    self.hand.sleep(SPECIAL_PACE_MS).await;
                }
            }
        }
        self.counts.specials_applied = applied;
    }

    async fn apply_one_link(&self, live_id: i32, spec: &crate::special::LinkSpec) -> bool {
        self.note(Weight::Line, format!("Configuring Wired Link ({live_id})"));
        self.hand.heard(|heard| heard.link_configs.remove(&live_id));
        self.hand.send(Order::AskLinkConfig(live_id));
        let Some(cfg) = self.hand.hear(SPECIAL_PATIENCE_MS, |heard| heard.link_configs.remove(&live_id)).await else {
            self.note(Weight::Trouble, format!("No answer from Wired Link ({live_id})."));
            return false;
        };
        let mut target_id = if !spec.network_name.is_empty() {
            cfg.networks.iter().find(|n| n.name == spec.network_name).map(|n| n.id.clone())
        } else {
            None
        }
        .or_else(|| {
            if !spec.network_id.is_empty() && spec.network_id != NO_LINK_NETWORK && cfg.networks.iter().any(|n| n.id == spec.network_id) {
                Some(spec.network_id.clone())
            } else {
                None
            }
        });
        if target_id.is_none() && !spec.network_name.is_empty() {
            self.hand.heard(|heard| heard.link_op = None);
            self.hand.send(Order::CreateLinkNetwork { id: live_id, name: spec.network_name.clone() });
            if let Some(reply) = self.hand.hear(SPECIAL_PATIENCE_MS, |heard| heard.link_op.take_if(|op| op.furni_id == live_id)).await {
                target_id = reply
                    .networks
                    .iter()
                    .find(|n| n.name == spec.network_name)
                    .map(|n| n.id.clone())
                    .or(reply.selected_network);
            }
            self.hand.sleep(SPECIAL_PACE_MS).await;
        }
        let network_id = target_id.unwrap_or_else(|| NO_LINK_NETWORK.to_owned());
        self.hand.heard(|heard| heard.link_op = None);
        self.hand.send(Order::SaveLinkConfig { id: live_id, network_id, receive_local: spec.receive_local });
        let reply = self.hand.hear(SPECIAL_PATIENCE_MS, |heard| heard.link_op.take_if(|op| op.furni_id == live_id)).await;
        match reply.map(|op| op.result_code) {
            Some(LINK_SAVED) => return true,
            Some(code) => self.note(Weight::Trouble, format!("The hotel refuses the settings of Wired Link ({live_id}): {code}")),
            None => self.note(Weight::Trouble, format!("No confirmation when saving Wired Link ({live_id}).")),
        }
        false
    }

    /// Restores custom furni variable values and remaps `furniIdLinks` references,
    /// reading back holders via `WiredGetAllVariableHolders` and retrying missing assignments (up to 4 passes).
    pub async fn apply_furni_variables(&mut self) {
        if !self.plan.may_wire || !self.plan.sets_wired {
            return;
        }
        let preset = self.plan.preset.clone();
        let total: usize = preset.furni.iter().map(|f| f.variables.len()).sum();
        if total == 0 {
            return;
        }
        let Some(found) = self.hand.ask_variables(VARIABLES_PATIENCE_MS).await else {
            self.note(Weight::Trouble, "The hotel did not send the room variables for furni values.");
            return;
        };
        let by_name: HashMap<String, (String, bool)> = found
            .into_iter()
            .filter(|var| var.is_custom && var.target == FURNI_TARGET)
            .map(|var| (repaired(&var.name), (var.id, var.has_value)))
            .collect();
        self.note(Weight::Title, format!("Restoring {total} furni variable values"));

        // Collect resolved (live_id, var_id, value, has_value) assignments once.
        let mut pending: Vec<(i32, String, i32, bool)> = Vec::new();
        let mut warned_missing_vars = HashMap::<String, ()>::new();
        for furni in &preset.furni {
            if furni.variables.is_empty() {
                continue;
            }
            let Some(&live_id) = self.real.get(&furni.id) else { continue };
            for (var_name, &raw_value) in &furni.variables {
                let clean = repaired(var_name);
                let Some((var_id, has_value)) = by_name.get(&clean) else {
                    if warned_missing_vars.insert(clean.clone(), ()).is_none() {
                        self.note(Weight::Trouble, format!("Variable \"{clean}\" not found in room: skipped."));
                    }
                    continue;
                };
                let (value, remapped, suspicious) =
                    resolve_variable_value(var_name, raw_value, &preset.furni_id_links, &self.real);
                if suspicious {
                    self.note(
                        Weight::Trouble,
                        format!("Variable \"{clean}\" on {} holds {value}, which looks like an unmapped furni ID.", furni.name),
                    );
                } else if remapped {
                    self.note(Weight::Detail, format!("Remapped furni ID link \"{clean}\": {raw_value} -> {value}"));
                }
                pending.push((live_id, var_id.clone(), value, *has_value));
            }
        }
        let initial_count = pending.len();
        if initial_count == 0 {
            return;
        }

        for pass in 1..=FURNI_VAR_PASSES {
            for (index, (live_id, var_id, value, _)) in pending.iter().enumerate() {
                self.hand.say(format!("Setting furni variables: {} of {}", index + 1, pending.len()));
                self.hand.go(Stage::Rest, index + 1, pending.len() + preset.specials.len());
                self.send_wired_var(*live_id, var_id, *value, true).await;
            }
            if pass == FURNI_VAR_PASSES {
                break;
            }
            // Read back holders for each referenced variable ID to confirm assignments stuck.
            let mut by_var: BTreeMap<String, Vec<(i32, i32, bool)>> = BTreeMap::new();
            for &(live_id, ref var_id, value, has_value) in &pending {
                by_var.entry(var_id.clone()).or_default().push((live_id, value, has_value));
            }
            let mut remaining = Vec::new();
            let mut got_any_reply = false;
            for (var_id, expected) in by_var {
                self.hand.heard(|heard| heard.variable_holders.remove(&var_id));
                self.hand.send(Order::AskVariableHolders(var_id.clone()));
                let Some(reply) = self.hand.hear(HOLDERS_VERIFY_MS, |heard| heard.variable_holders.remove(&var_id)).await else {
                    if !got_any_reply {
                        // Hotel does not answer holder queries here; accept pass 1 without stalling.
                        self.counts.furni_vars_applied = initial_count;
                        return;
                    }
                    continue;
                };
                got_any_reply = true;
                let live_holders: HashMap<i32, i32> = reply.holders.into_iter().collect();
                for (live_id, value, has_value) in expected {
                    let ok = match live_holders.get(&live_id) {
                        Some(&seen) => !has_value || seen == value,
                        None => false,
                    };
                    if !ok {
                        remaining.push((live_id, var_id.clone(), value, has_value));
                    }
                }
            }
            if remaining.is_empty() {
                break;
            }
            pending = remaining;
        }
        self.counts.furni_vars_applied = initial_count;
    }
}
