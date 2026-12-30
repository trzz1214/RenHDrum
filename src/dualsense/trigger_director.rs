//! DualSense adaptive trigger director.
//!
//! High-level coordinator built on top of Tier 2 `TriggerPreset`:
//! - Accepts semantic intents (`DRAW`, `AIM`, `CHARGE`, `ENGINE`, `BRAKE`, `THROTTLE`,
//!   events `FIRE`, `EMPTY`, `IMPACT`, and global release `MENU`, `QUIET`), OR
//! - Infers intents from equipped item kind (`BOW`, `AIM_TOOL`, `SPELL`, `HEAVY`, `GUN`,
//!   `VEHICLE`), analog pull depth, ammo count, and game rumble amplitude.
//! - Handles 80 ms item & intent anti-chatter hold, 150 ms event priority, 150 ms host
//!   silence timeout, rumble hysteresis with a 30% floor, and single-shot Off release
//!   back to Tier 1 (`TriTrigger`).

use super::kart_trigger::KartTrigger;
use super::trigger_effect::DualSenseTriggerEffect;
use super::trigger_preset::{
    TriggerPreset, KNOCK_MS, PRESET_BRAKE, PRESET_EMPTY_SOFT, PRESET_ENGINE_ROUGH,
    PRESET_HEAVY_LOAD, PRESET_IMPACT_PULSE, PRESET_KNOCK, PRESET_TENSION, PRESET_THROTTLE,
    PRESET_TWO_STAGE,
};

pub const SIDE_LEFT: u8 = 0;
pub const SIDE_RIGHT: u8 = 1;

pub const INTENT_NONE: u8 = 0;
pub const INTENT_DRAW: u8 = 1;
pub const INTENT_AIM: u8 = 2;
pub const INTENT_CHARGE: u8 = 3;
pub const INTENT_ENGINE: u8 = 4;
pub const INTENT_BRAKE: u8 = 5;
pub const INTENT_THROTTLE: u8 = 6;
pub const INTENT_FIRE: u8 = 7;
pub const INTENT_EMPTY: u8 = 8;
pub const INTENT_IMPACT: u8 = 9;
pub const INTENT_MENU: u8 = 10;
pub const INTENT_QUIET: u8 = 11;
pub const INTENT_KNOCK: u8 = 12;

pub const ITEM_NONE: u8 = 0;
pub const ITEM_BOW: u8 = 1;
pub const ITEM_AIM_TOOL: u8 = 2;
pub const ITEM_SPELL: u8 = 3;
pub const ITEM_HEAVY: u8 = 4;
pub const ITEM_GUN: u8 = 5;
pub const ITEM_VEHICLE: u8 = 6;
pub const ITEM_KART: u8 = 7;

/// New item must be held at least this long before switching (`oot_trigger.h:54` `OOT_TRIG_SEL_HOLD_NS`).
pub const ITEM_HOLD_MS: u32 = 80;
/// New sustained intent must hold this long to replace another active sustained intent (`oot_trigger.h:54`).
pub const INTENT_HOLD_MS: u32 = 80;
/// Host silence beyond this releases the trigger once and returns control to Tier 1.
pub const INTENT_TIMEOUT_MS: u32 = 150;
/// One-shot event overlay duration (`trigger_preset.rs` `IMPACT_DURATION_MS`, `renhdrum_recomp_bridge.c:697,1628`).
pub const EVENT_PULSE_MS: u32 = 150;
/// Pull depth threshold above which the trigger counts as pulled (`oot_trigger.h:55` `OOT_TRIG_PULL_MIN`).
pub const PULL_MIN: f32 = 0.03;
/// Deep-squeeze threshold for `ITEM_AIM_TOOL` to fire (`oot_trigger.h:35` `OOT_TRIG_DEEP_AT_DEFAULT`).
pub const DEEP_FIRE_DEPTH: f32 = 0.95;
/// Game rumble amplitude that turns active rumble tracking on (`oot_trigger.h:39` `OOT_TRIG_RUMBLE_ON_DEFAULT`).
pub const RUMBLE_ON_THRESH: f32 = 0.03;
/// Game rumble amplitude below which off-hysteresis begins (`oot_trigger.h:40` `OOT_TRIG_RUMBLE_OFF_DEFAULT`).
pub const RUMBLE_OFF_THRESH: f32 = 0.015;
/// Duration game rumble must stay below `RUMBLE_OFF_THRESH` before turning off (`oot_trigger.h:41` `OOT_TRIG_RUMBLE_OFF_NS`).
pub const RUMBLE_OFF_HOLD_MS: u32 = 100;
/// Minimum level share while rumble-modulated (`oot_trigger.h:42` `OOT_TRIG_QUAKE_MIN`).
pub const RUMBLE_FLOOR_SHARE: f32 = 0.30;
/// Game rumble amplitude indicating a `ITEM_HEAVY` strike (`oot_trigger.h:43` `OOT_TRIG_HAMMER_HIT_DEFAULT`).
pub const HEAVY_HIT_RUMBLE: f32 = 0.06;

/// Default sustained level for `ITEM_AIM_TOOL` (`oot_trigger.h:30` `OOT_TRIG_HOOK_DEFAULT`).
pub const AIM_TOOL_LEVEL: f32 = 1.0;
/// Default sustained level for `ITEM_SPELL` (`oot_trigger.h:31` `OOT_TRIG_DIN_DEFAULT`).
pub const SPELL_LEVEL: f32 = 0.60;
/// Default sustained level for `ITEM_HEAVY` wind-up (`oot_trigger.h:32` `OOT_TRIG_HAMMER_DEFAULT`).
pub const HEAVY_LOAD_LEVEL: f32 = 0.40;
/// Default sustained level for `ITEM_HEAVY` post-strike quake (`oot_trigger.h:45` `OOT_TRIG_QUAKE_DEFAULT`).
pub const HEAVY_QUAKE_LEVEL: f32 = 0.70;
/// Minimum duration (ms) to sustain post-strike quake after `ITEM_HEAVY` hits even if game rumble drops early.
pub const HEAVY_QUAKE_MIN_MS: u32 = 450;
/// Default level for `FIRE` / `IMPACT` / `EMPTY` events (`oot_trigger.h:33,44`).
pub const PULSE_DEFAULT_LEVEL: f32 = 1.0;

const OFF_BYTES: [u8; DualSenseTriggerEffect::SIZE] = [
    DualSenseTriggerEffect::MODE_OFF,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
];

#[derive(Debug, Clone, Copy)]
struct EventState {
    preset_id: u8,
    level: f32,
    start_ms: u32,
    duration_ms: u32,
}

#[derive(Debug, Clone)]
struct TriggerSide {
    preset: TriggerPreset,
    active_sustained: Option<(u8, f32)>,
    last_sustained_ms: Option<u32>,
    pending_sustained: Option<(u8, f32, u32)>,
    active_event: Option<EventState>,
    pending_off: bool,
    emitted_non_off: bool,
    direct_override: bool,

    active_item: u8,
    cand_item: u8,
    cand_item_since_ms: Option<u32>,
    ammo: i32,
    pull_depth: f32,
    item_pulled: bool,
    last_pull_ms: Option<u32>,
    deep_latched: bool,
    bow_shot_latched: bool,
    heavy_struck: bool,
    heavy_struck_at: u32,
    spell_rumbled: bool,
    gun_empty_fired: bool,
}

impl Default for TriggerSide {
    fn default() -> Self {
        Self {
            preset: TriggerPreset::new(),
            active_sustained: None,
            last_sustained_ms: None,
            pending_sustained: None,
            active_event: None,
            pending_off: false,
            emitted_non_off: false,
            direct_override: false,
            active_item: ITEM_NONE,
            cand_item: ITEM_NONE,
            cand_item_since_ms: None,
            ammo: -1,
            pull_depth: 0.0,
            item_pulled: false,
            last_pull_ms: None,
            deep_latched: false,
            bow_shot_latched: false,
            heavy_struck: false,
            heavy_struck_at: 0,
            spell_rumbled: false,
            gun_empty_fired: false,
        }
    }
}

impl TriggerSide {
    fn release_to_off(&mut self) {
        self.active_sustained = None;
        self.last_sustained_ms = None;
        self.pending_sustained = None;
        if self.active_event.is_none() && self.emitted_non_off {
            self.preset.reset();
            self.emitted_non_off = false;
            self.pending_off = true;
        }
    }

    fn force_all_off(&mut self) {
        let was_active =
            self.emitted_non_off || self.active_sustained.is_some() || self.active_event.is_some();
        self.active_sustained = None;
        self.last_sustained_ms = None;
        self.pending_sustained = None;
        self.active_event = None;
        self.direct_override = false;
        self.preset.reset();
        self.emitted_non_off = false;
        if was_active {
            self.pending_off = true;
        }
    }

    fn report_sustained(&mut self, intent: u8, level: f32, now_ms: u32) {
        self.pending_off = false;
        match self.active_sustained {
            None => {
                self.active_sustained = Some((intent, level));
                self.last_sustained_ms = Some(now_ms);
                self.pending_sustained = None;
            }
            Some((cur, _)) if cur == intent => {
                self.active_sustained = Some((intent, level));
                self.last_sustained_ms = Some(now_ms);
                self.pending_sustained = None;
            }
            Some(_) => {
                // Keep the current sustained intent alive while waiting for 80 ms hold.
                self.last_sustained_ms = Some(now_ms);
                match self.pending_sustained {
                    Some((pend, _, since)) if pend == intent => {
                        if now_ms.wrapping_sub(since) >= INTENT_HOLD_MS {
                            self.active_sustained = Some((intent, level));
                            self.pending_sustained = None;
                        } else {
                            self.pending_sustained = Some((intent, level, since));
                        }
                    }
                    _ => {
                        self.pending_sustained = Some((intent, level, now_ms));
                    }
                }
            }
        }
    }

    fn set_sustained_immediate(&mut self, intent: u8, level: f32, now_ms: u32) {
        self.pending_off = false;
        self.active_sustained = Some((intent, level));
        self.last_sustained_ms = Some(now_ms);
        self.pending_sustained = None;
    }

    fn start_event(&mut self, preset_id: u8, level: f32, now_ms: u32) {
        self.start_event_for(preset_id, level, now_ms, EVENT_PULSE_MS);
    }

    fn start_event_for(&mut self, preset_id: u8, level: f32, now_ms: u32, duration_ms: u32) {
        self.pending_off = false;
        if let Some(ev) = self.active_event {
            if now_ms.wrapping_sub(ev.start_ms) < ev.duration_ms {
                return;
            }
        }
        self.active_event = Some(EventState {
            preset_id,
            level,
            start_ms: now_ms,
            duration_ms,
        });
    }

    fn advance_timers(&mut self, now_ms: u32) {
        if let Some(ev) = self.active_event {
            if now_ms.wrapping_sub(ev.start_ms) >= ev.duration_ms {
                self.active_event = None;
                if self.active_sustained.is_none() && self.emitted_non_off {
                    self.preset.reset();
                    self.emitted_non_off = false;
                    self.pending_off = true;
                }
            }
        }

        if let Some((pend_intent, pend_level, since)) = self.pending_sustained {
            if now_ms.wrapping_sub(since) >= INTENT_HOLD_MS {
                self.active_sustained = Some((pend_intent, pend_level));
                self.pending_sustained = None;
            }
        }

        if self.active_sustained.is_some() {
            if let Some(last) = self.last_sustained_ms {
                if now_ms.wrapping_sub(last) > INTENT_TIMEOUT_MS {
                    self.active_sustained = None;
                    self.pending_sustained = None;
                    self.last_sustained_ms = None;
                    self.direct_override = false;
                    if self.active_event.is_none() && self.emitted_non_off {
                        self.preset.reset();
                        self.emitted_non_off = false;
                        self.pending_off = true;
                    }
                }
            }
        }
    }
}

#[inline]
fn is_sustained_intent(intent: u8) -> bool {
    matches!(
        intent,
        INTENT_DRAW | INTENT_AIM | INTENT_CHARGE | INTENT_ENGINE | INTENT_BRAKE | INTENT_THROTTLE
    )
}

#[inline]
fn intent_to_preset(intent: u8) -> Option<u8> {
    match intent {
        INTENT_DRAW => Some(PRESET_TENSION),
        INTENT_AIM => Some(PRESET_TWO_STAGE),
        INTENT_CHARGE => Some(PRESET_HEAVY_LOAD),
        INTENT_ENGINE => Some(PRESET_ENGINE_ROUGH),
        INTENT_BRAKE => Some(PRESET_BRAKE),
        INTENT_THROTTLE => Some(PRESET_THROTTLE),
        _ => None,
    }
}

#[inline]
fn depth_to_u8(depth01: f32) -> u8 {
    if !depth01.is_finite() {
        return 0;
    }
    (depth01.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[inline]
fn sanitize_event_level(level: f32, default: f32) -> f32 {
    if level.is_finite() && level > 0.0 {
        level.clamp(0.0, 1.0)
    } else {
        default
    }
}

fn parse_item_code(raw: &str) -> Option<i32> {
    let s = raw.trim();
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(hex, 16).ok().map(|v| v as i32)
    } else {
        s.parse::<i32>().ok()
    }
}

fn parse_item_kind(raw: &str) -> Option<u8> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "NONE" | "0" => Some(ITEM_NONE),
        "BOW" | "1" => Some(ITEM_BOW),
        "AIM_TOOL" | "AIM" | "2" => Some(ITEM_AIM_TOOL),
        "SPELL" | "3" => Some(ITEM_SPELL),
        "HEAVY" | "4" => Some(ITEM_HEAVY),
        "GUN" | "5" => Some(ITEM_GUN),
        "VEHICLE" | "6" => Some(ITEM_VEHICLE),
        "KART" | "7" => Some(ITEM_KART),
        _ => None,
    }
}

/// High-level adaptive trigger director managing L2 (`side = 0`) and R2 (`side = 1`).
#[derive(Debug, Clone, Default)]
pub struct TriggerDirector {
    sides: [TriggerSide; 2],
    kart: KartTrigger,
    item_rules: Vec<(i32, u8)>,
    rumble_amp: f32,
    rumble_active: bool,
    rumble_low_since_ms: Option<u32>,
    rumble_peak: f32,
    quiet_mode: bool,
    last_seen_ms: Option<u32>,
    /// Per-side owner: `false` = RenHDrum drives the trigger, `true` = the host game does.
    external: [bool; 2],
}

impl TriggerDirector {
    /// Chooses who drives the DualSense trigger effect of `side` (`0 = L2`, `1 = R2`).
    /// While `external` is `true`, [`Self::tick`] never produces a trigger payload for that
    /// side (HD haptics and speaker are unaffected). Returns `false` for an invalid side.
    pub fn set_trigger_external(&mut self, side: u8, external: bool) -> bool {
        if side > SIDE_RIGHT {
            return false;
        }
        let idx = side as usize;
        let was_external = self.external[idx];
        self.external[idx] = external;
        if was_external && !external {
            self.kart.forget_last_sent(side);
            self.sides[idx].preset.reset();
        }
        true
    }

    /// Whether the host game owns the trigger of `side`.
    pub fn is_trigger_external(&self, side: u8) -> bool {
        side <= SIDE_RIGHT && self.external[side as usize]
    }

    /// Creates a new director with both triggers idle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Global trigger strength in percent (`1..=100`, 100 = unchanged) for both sides.
    pub fn set_strength_percent(&mut self, percent: i32) {
        for s in &mut self.sides {
            s.preset.set_strength_percent(percent);
        }
        self.kart.set_strength_percent(percent);
    }

    fn tick_clock(&mut self, now_ms: u32) -> u32 {
        let now_ms = match self.last_seen_ms {
            Some(p) if (now_ms.wrapping_sub(p) as i32) < 0 => p,
            _ => now_ms,
        };
        self.last_seen_ms = Some(now_ms);
        now_ms
    }

    fn advance_rumble(&mut self, now_ms: u32) {
        if self.rumble_active && self.rumble_amp < RUMBLE_OFF_THRESH {
            if let Some(since) = self.rumble_low_since_ms {
                if now_ms.wrapping_sub(since) >= RUMBLE_OFF_HOLD_MS {
                    self.rumble_active = false;
                    self.rumble_low_since_ms = None;
                    self.rumble_peak = 0.0;
                }
            }
        }
    }

    fn advance_item_holds(&mut self, now_ms: u32) {
        for (idx, side) in self.sides.iter_mut().enumerate() {
            if side.cand_item != side.active_item {
                match side.cand_item_since_ms {
                    None => side.cand_item_since_ms = Some(now_ms),
                    Some(since) if now_ms.wrapping_sub(since) >= ITEM_HOLD_MS => {
                        let prev_item = side.active_item;
                        side.active_item = side.cand_item;
                        side.cand_item_since_ms = None;
                        side.deep_latched = false;
                        side.bow_shot_latched = false;
                        side.heavy_struck = false;
                        side.heavy_struck_at = 0;
                        side.spell_rumbled = false;
                        side.gun_empty_fired = false;
                        if side.active_item == ITEM_KART && prev_item != ITEM_KART {
                            side.active_sustained = None;
                            side.last_sustained_ms = None;
                            side.pending_sustained = None;
                            side.active_event = None;
                            side.preset.reset();
                        } else if prev_item == ITEM_KART && side.active_item != ITEM_KART {
                            self.kart.mark_sent_off(idx as u8);
                            if !side.direct_override {
                                side.release_to_off();
                            }
                        } else if !side.direct_override && side.active_item == ITEM_NONE {
                            side.release_to_off();
                        }
                    }
                    Some(_) => {}
                }
            }
        }
    }

    fn update_rumble_driven_items(&mut self, now_ms: u32) {
        if self.quiet_mode {
            return;
        }
        for side in &mut self.sides {
            if side.direct_override || !side.item_pulled {
                continue;
            }
            let fresh_pull = side
                .last_pull_ms
                .is_some_and(|t| now_ms.wrapping_sub(t) <= INTENT_TIMEOUT_MS);
            if !fresh_pull {
                continue;
            }
            match side.active_item {
                ITEM_SPELL => {
                    if self.rumble_active {
                        side.spell_rumbled = true;
                    }
                    if side.spell_rumbled && !self.rumble_active {
                        side.release_to_off();
                    }
                }
                ITEM_HEAVY => {
                    if !side.heavy_struck && self.rumble_amp >= HEAVY_HIT_RUMBLE {
                        side.heavy_struck = true;
                        side.heavy_struck_at = now_ms;
                        side.start_event(PRESET_IMPACT_PULSE, PULSE_DEFAULT_LEVEL, now_ms);
                        side.set_sustained_immediate(INTENT_ENGINE, HEAVY_QUAKE_LEVEL, now_ms);
                    } else if side.heavy_struck {
                        if self.rumble_active
                            || now_ms.wrapping_sub(side.heavy_struck_at) < HEAVY_QUAKE_MIN_MS
                        {
                            side.set_sustained_immediate(INTENT_ENGINE, HEAVY_QUAKE_LEVEL, now_ms);
                        } else {
                            side.release_to_off();
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn modulated_level(&self, intent: u8, base_level: f32) -> f32 {
        if self.rumble_active && matches!(intent, INTENT_CHARGE | INTENT_ENGINE) {
            let share = if self.rumble_peak > 0.0 {
                (self.rumble_amp / self.rumble_peak).clamp(0.0, 1.0)
            } else {
                1.0
            };
            (base_level * share.max(RUMBLE_FLOOR_SHARE)).clamp(0.0, 1.0)
        } else {
            base_level.clamp(0.0, 1.0)
        }
    }

    /// Reports an explicit intent for `side` (`0 = L2`, `1 = R2`).
    /// Direct sustained intents override item inference until `INTENT_NONE` or timeout.
    pub fn intent(&mut self, side: u8, intent: u8, level: f32, now_ms: u32) {
        if side > SIDE_RIGHT {
            return;
        }
        let now_ms = self.tick_clock(now_ms);
        self.advance_rumble(now_ms);
        self.advance_item_holds(now_ms);

        let idx = side as usize;
        self.sides[idx].advance_timers(now_ms);

        match intent {
            INTENT_MENU | INTENT_QUIET => {
                let was_quiet = self.quiet_mode;
                self.quiet_mode = true;
                for s in &mut self.sides {
                    let had_activity = s.emitted_non_off
                        || s.active_sustained.is_some()
                        || s.active_event.is_some();
                    s.force_all_off();
                    if !was_quiet || had_activity {
                        s.pending_off = true;
                    }
                }
            }
            INTENT_FIRE => {
                if self.quiet_mode {
                    return;
                }
                let s = &mut self.sides[idx];
                if matches!(s.active_sustained, Some((INTENT_DRAW, _))) {
                    s.release_to_off();
                } else {
                    let lvl = sanitize_event_level(level, PULSE_DEFAULT_LEVEL);
                    s.start_event(PRESET_IMPACT_PULSE, lvl, now_ms);
                }
            }
            INTENT_IMPACT => {
                if self.quiet_mode {
                    return;
                }
                let lvl = sanitize_event_level(level, PULSE_DEFAULT_LEVEL);
                self.sides[idx].start_event(PRESET_IMPACT_PULSE, lvl, now_ms);
            }
            INTENT_KNOCK => {
                if self.quiet_mode {
                    return;
                }
                let lvl = sanitize_event_level(level, PULSE_DEFAULT_LEVEL);
                self.sides[idx].start_event_for(PRESET_KNOCK, lvl, now_ms, KNOCK_MS);
            }
            INTENT_EMPTY => {
                if self.quiet_mode {
                    return;
                }
                let lvl = sanitize_event_level(level, PULSE_DEFAULT_LEVEL);
                self.sides[idx].start_event(PRESET_EMPTY_SOFT, lvl, now_ms);
            }
            INTENT_NONE => {
                self.quiet_mode = false;
                let s = &mut self.sides[idx];
                s.direct_override = false;
                s.release_to_off();
            }
            x if is_sustained_intent(x) => {
                self.quiet_mode = false;
                let s = &mut self.sides[idx];
                s.direct_override = true;
                if !level.is_finite() || level <= 0.0 {
                    s.release_to_off();
                } else {
                    s.report_sustained(x, level.clamp(0.0, 1.0), now_ms);
                }
            }
            _ => {}
        }
    }

    /// Assigns an item kind (`ITEM_*`) to `side` (`0 = L2`, `1 = R2`).
    /// New items take effect once held continuously for at least `ITEM_HOLD_MS` (80 ms).
    pub fn item(&mut self, side: u8, kind: u8) {
        if side > SIDE_RIGHT {
            return;
        }
        let kind = if kind <= ITEM_KART { kind } else { ITEM_NONE };
        let s = &mut self.sides[side as usize];
        if kind == s.active_item || kind != s.cand_item {
            s.cand_item = kind;
            s.cand_item_since_ms = None;
        }
    }

    /// Looks up raw game item `code` in the rule table and assigns its `ITEM_*` kind.
    pub fn item_by_code(&mut self, side: u8, code: i32) {
        let kind = self
            .item_rules
            .iter()
            .rev()
            .find(|(c, _)| *c == code)
            .map(|(_, k)| *k)
            .unwrap_or(ITEM_NONE);
        self.item(side, kind);
    }

    /// Parses `code=KIND` lines (`#` comments, hex `0x...` or decimal) into the item rule table.
    /// Returns the number of parsed rules.
    pub fn set_item_rules(&mut self, rules: &str) -> usize {
        self.item_rules.clear();
        for raw_line in rules.lines() {
            let no_comment = raw_line.split('#').next().unwrap_or("").trim();
            if no_comment.is_empty() {
                continue;
            }
            let Some((lhs, rhs)) = no_comment.split_once('=') else {
                continue;
            };
            let Some(code) = parse_item_code(lhs) else {
                continue;
            };
            let Some(kind) = parse_item_kind(rhs) else {
                continue;
            };
            if let Some(existing) = self.item_rules.iter_mut().find(|(c, _)| *c == code) {
                existing.1 = kind;
            } else {
                self.item_rules.push((code, kind));
            }
        }
        self.item_rules.len()
    }

    /// Reports analog trigger pull depth (`0.0..=1.0`) for `side` and updates item-based intents.
    pub fn pull(&mut self, side: u8, depth01: f32, now_ms: u32) {
        if side > SIDE_RIGHT {
            return;
        }
        let now_ms = self.tick_clock(now_ms);
        self.advance_rumble(now_ms);
        self.advance_item_holds(now_ms);

        let depth = if depth01.is_finite() {
            depth01.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pulled = depth > PULL_MIN;
        let idx = side as usize;
        let s = &mut self.sides[idx];
        s.advance_timers(now_ms);

        let was_pulled = s.item_pulled;
        s.pull_depth = depth;
        s.item_pulled = pulled;
        s.last_pull_ms = Some(now_ms);

        if !pulled {
            s.deep_latched = false;
            s.bow_shot_latched = false;
            s.heavy_struck = false;
            s.heavy_struck_at = 0;
            s.spell_rumbled = false;
            s.gun_empty_fired = false;
        }

        if self.quiet_mode || s.direct_override {
            return;
        }

        match s.active_item {
            ITEM_NONE => {
                s.release_to_off();
            }
            ITEM_BOW => {
                if s.ammo == 0 {
                    s.release_to_off();
                } else if pulled {
                    if !s.bow_shot_latched {
                        s.report_sustained(INTENT_DRAW, depth, now_ms);
                    }
                } else if was_pulled {
                    // Release fires the bow/slingshot: one-shot OFF, no pulse.
                    s.release_to_off();
                }
            }
            ITEM_AIM_TOOL => {
                if !pulled {
                    s.release_to_off();
                } else if !s.deep_latched && depth >= DEEP_FIRE_DEPTH {
                    s.deep_latched = true;
                    s.active_sustained = None;
                    s.last_sustained_ms = None;
                    s.pending_sustained = None;
                    s.start_event(PRESET_IMPACT_PULSE, PULSE_DEFAULT_LEVEL, now_ms);
                } else if !s.deep_latched {
                    s.report_sustained(INTENT_AIM, AIM_TOOL_LEVEL, now_ms);
                }
            }
            ITEM_SPELL => {
                if !pulled {
                    s.release_to_off();
                } else {
                    if self.rumble_active {
                        s.spell_rumbled = true;
                    }
                    if !s.spell_rumbled || self.rumble_active {
                        s.report_sustained(INTENT_ENGINE, SPELL_LEVEL, now_ms);
                    } else {
                        s.release_to_off();
                    }
                }
            }
            ITEM_HEAVY => {
                if !pulled {
                    s.release_to_off();
                } else if !s.heavy_struck && self.rumble_amp >= HEAVY_HIT_RUMBLE {
                    s.heavy_struck = true;
                    s.heavy_struck_at = now_ms;
                    s.start_event(PRESET_IMPACT_PULSE, PULSE_DEFAULT_LEVEL, now_ms);
                    s.set_sustained_immediate(INTENT_ENGINE, HEAVY_QUAKE_LEVEL, now_ms);
                } else if !s.heavy_struck {
                    s.report_sustained(INTENT_CHARGE, HEAVY_LOAD_LEVEL, now_ms);
                } else if self.rumble_active
                    || now_ms.wrapping_sub(s.heavy_struck_at) < HEAVY_QUAKE_MIN_MS
                {
                    s.set_sustained_immediate(INTENT_ENGINE, HEAVY_QUAKE_LEVEL, now_ms);
                } else {
                    s.release_to_off();
                }
            }
            ITEM_GUN => {
                if !pulled {
                    s.release_to_off();
                } else if s.ammo == 0 {
                    s.active_sustained = None;
                    s.last_sustained_ms = None;
                    s.pending_sustained = None;
                    if !s.gun_empty_fired {
                        s.gun_empty_fired = true;
                        s.start_event(PRESET_EMPTY_SOFT, PULSE_DEFAULT_LEVEL, now_ms);
                    }
                } else {
                    s.gun_empty_fired = false;
                    s.report_sustained(INTENT_CHARGE, depth, now_ms);
                }
            }
            ITEM_VEHICLE => {
                if !pulled {
                    s.release_to_off();
                } else {
                    let intent = if side == SIDE_LEFT {
                        INTENT_BRAKE
                    } else {
                        INTENT_THROTTLE
                    };
                    s.report_sustained(intent, depth, now_ms);
                }
            }
            ITEM_KART => {}
            _ => {}
        }
    }

    /// Reports current ammo for `side` (`-1` = unknown / infinite).
    pub fn ammo(&mut self, side: u8, n: i32) {
        if side > SIDE_RIGHT {
            return;
        }
        let s = &mut self.sides[side as usize];
        let prev = s.ammo;
        s.ammo = n;
        if self.quiet_mode || s.direct_override {
            return;
        }
        if s.active_item == ITEM_BOW && s.item_pulled && prev > 0 && n >= 0 && n < prev {
            s.bow_shot_latched = true;
            s.release_to_off();
        } else if s.active_item == ITEM_GUN && n == 0 {
            if s.item_pulled && !s.gun_empty_fired {
                s.active_sustained = None;
                s.last_sustained_ms = None;
                s.pending_sustained = None;
                s.gun_empty_fired = true;
                if let Some(now_ms) = self.last_seen_ms {
                    s.start_event(PRESET_EMPTY_SOFT, PULSE_DEFAULT_LEVEL, now_ms);
                }
            }
        } else if n > 0 {
            s.gun_empty_fired = false;
        }
    }

    /// Reports current normalized game rumble amplitude (`0.0..=1.0`).
    pub fn game_rumble(&mut self, amp01: f32, now_ms: u32) {
        let now_ms = self.tick_clock(now_ms);
        self.advance_item_holds(now_ms);

        let amp = if amp01.is_finite() {
            amp01.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.rumble_amp = amp;

        if amp >= RUMBLE_ON_THRESH {
            self.rumble_active = true;
            self.rumble_low_since_ms = None;
            self.rumble_peak = self.rumble_peak.max(amp);
        } else if self.rumble_active && amp < RUMBLE_OFF_THRESH {
            if self.rumble_low_since_ms.is_none() {
                self.rumble_low_since_ms = Some(now_ms);
            }
            self.advance_rumble(now_ms);
        } else {
            self.rumble_low_since_ms = None;
        }

        self.update_rumble_driven_items(now_ms);
    }

    /// Reports kart racing inputs (`steer` in `-1.0..=1.0`, `accel`: `-1 = unknown, 0 = off, 1 = held`,
    /// `in_race`, timestamp). Trigger depths come from `pull()` and rumble amplitude from `game_rumble()`.
    pub fn racing(&mut self, steer: f32, accel: i8, in_race: bool, now_ms: u32) {
        let now_ms = self.tick_clock(now_ms);
        self.advance_rumble(now_ms);
        self.advance_item_holds(now_ms);

        let l2 = depth_to_u8(self.sides[SIDE_LEFT as usize].pull_depth);
        let r2 = depth_to_u8(self.sides[SIDE_RIGHT as usize].pull_depth);
        self.kart
            .update(l2, r2, steer, accel, in_race, self.rumble_amp, now_ms);
    }

    /// Reports the game's real drift charge tier for kart racing.
    /// `-1` (or any negative value) restores the internal timer; `0..=3` selects game-reported
    /// mode (`> 3` clamps to `3`). Reporting while not drifting is treated as `0`.
    pub fn racing_charge(&mut self, level: i32) {
        self.kart.set_drift_tier(level);
    }

    /// Reports a kart collision (`< 0` = guess from rumble, `0` = game-reported mode, `> 0` = hit now).
    pub fn racing_impact(&mut self, level: i32) {
        self.kart.set_impact(level);
    }

    /// Advances kart Xbox trigger output for `side` (`0 = L2`, `1 = R2`).
    /// Returns `Some(level)` (multiple of 655, scaled by strength percent) when an `ITEM_KART`
    /// side changes level, `Some(0)` once when leaving `ITEM_KART` / entering a direct override
    /// or quiet mode after emitting a non-zero level, or `None` when unchanged.
    pub fn tick_xbox(&mut self, side: u8, now_ms: u32) -> Option<u16> {
        if side > SIDE_RIGHT {
            return None;
        }
        let now_ms = self.tick_clock(now_ms);
        self.advance_item_holds(now_ms);

        let s = &self.sides[side as usize];
        if self.quiet_mode || s.active_item != ITEM_KART || s.direct_override {
            return self.kart.force_xbox_off(side);
        }
        self.kart.tick_xbox(side, now_ms)
    }

    /// Advances timers for `side` and writes an 11-byte DualSense trigger payload when needed.
    /// Returns `true` when `out` was written (active preset change or one-shot Off), `false` otherwise.
    pub fn tick(
        &mut self,
        side: u8,
        now_ms: u32,
        out: &mut [u8; DualSenseTriggerEffect::SIZE],
    ) -> bool {
        if side > SIDE_RIGHT {
            return false;
        }
        let now_ms = self.tick_clock(now_ms);
        self.advance_rumble(now_ms);
        self.advance_item_holds(now_ms);
        self.update_rumble_driven_items(now_ms);
        if self.external[side as usize] {
            return false;
        }

        let idx = side as usize;
        if self.sides[idx].active_item == ITEM_KART && !self.sides[idx].direct_override {
            if self.quiet_mode {
                let s = &mut self.sides[idx];
                if s.pending_off || s.emitted_non_off {
                    s.pending_off = false;
                    s.emitted_non_off = false;
                    self.kart.mark_sent_off(side);
                    *out = OFF_BYTES;
                    return true;
                }
                return false;
            }
            if self.kart.tick_bytes(side, now_ms, out) {
                self.sides[idx].emitted_non_off = *out != OFF_BYTES;
                self.sides[idx].pending_off = false;
                return true;
            }
            return false;
        }

        self.sides[idx].advance_timers(now_ms);

        // Extract modulation parameters before mutably borrowing `self.sides[idx]`.
        let modulated_sustained = self.sides[idx]
            .active_sustained
            .map(|(intent, base)| (intent, self.modulated_level(intent, base)));

        let s = &mut self.sides[idx];

        if let Some(ev) = s.active_event {
            s.preset.set(ev.preset_id, ev.level, now_ms);
            if s.preset.tick(now_ms, out) {
                s.emitted_non_off = *out != OFF_BYTES;
                self.kart.forget_last_sent(side);
                return true;
            }
            return false;
        }

        if let Some((intent, level)) = modulated_sustained {
            if let Some(preset_id) = intent_to_preset(intent) {
                s.preset.set(preset_id, level, now_ms);
                if s.preset.tick(now_ms, out) {
                    s.emitted_non_off = *out != OFF_BYTES;
                    self.kart.forget_last_sent(side);
                    return true;
                }
                return false;
            }
        }

        if s.pending_off {
            s.pending_off = false;
            s.emitted_non_off = false;
            *out = OFF_BYTES;
            self.kart.forget_last_sent(side);
            return true;
        }

        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dualsense::trigger_preset::{
        PRESET_ABS_BRAKE, PRESET_AUTO_FIRE, PRESET_BRAKE, PRESET_CRISP_SHOT, PRESET_EMPTY_SOFT,
        PRESET_ENGINE_ROUGH, PRESET_HEAVY_LOAD, PRESET_IMPACT_PULSE, PRESET_JAMMED, PRESET_TENSION,
        PRESET_THROTTLE, PRESET_TWO_STAGE, PRESET_WHEELSPIN,
    };

    const OOT_RULES: &str = "\
# Zelda OoT R-slot items (oot_trigger.h:57-59)
0x04 = BOW         # Fairy Slingshot
0x1E = BOW         # Fairy Bow
0x2E = BOW         # Fire Arrow
0x2F = BOW         # Ice Arrow
0x30 = BOW         # Light Arrow
0x05 = AIM_TOOL    # Hookshot
0x06 = AIM_TOOL    # Longshot
0x0A = SPELL       # Din's Fire
0x07 = HEAVY       # Megaton Hammer
";

    fn tick_opt(d: &mut TriggerDirector, side: u8, ms: u32) -> Option<[u8; 11]> {
        let mut out = [0u8; 11];
        d.tick(side, ms, &mut out).then_some(out)
    }

    fn expected_preset(id: u8, level: f32) -> [u8; 11] {
        let mut p = TriggerPreset::new();
        p.set(id, level, 0);
        let mut out = [0u8; 11];
        assert!(p.tick(0, &mut out));
        out
    }

    #[test]
    fn item_rules_parsing_oot_table_and_comments() {
        let mut d = TriggerDirector::new();
        let count = d.set_item_rules(OOT_RULES);
        assert_eq!(count, 9);

        // Verify duplicate override & malformed lines ignored cleanly.
        let count2 = d.set_item_rules(
            "# header\n\
             bad_line_no_eq\n\
             0xZZ=BOW\n\
             0x04=UNKNOWN_KIND\n\
             0x04 = BOW\n\
             0x04 = GUN # later wins\n\
             42 = vehicle\n",
        );
        assert_eq!(count2, 2);

        // Unknown code maps to ITEM_NONE (no resistance).
        d.item_by_code(SIDE_RIGHT, 0x77);
        d.pull(SIDE_RIGHT, 0.8, 0);
        d.pull(SIDE_RIGHT, 0.8, 100);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 100), None);
    }

    #[test]
    fn oot_slingshot_and_bow_draw_release_ammo_and_empty() {
        let mut d = TriggerDirector::new();
        d.set_item_rules(OOT_RULES);

        // Equip Fairy Bow (0x1E) and hold >= 80 ms.
        d.ammo(SIDE_RIGHT, 10);
        d.item_by_code(SIDE_RIGHT, 0x1E);
        d.pull(SIDE_RIGHT, 0.5, 0);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 50), None); // < 80 ms hold

        d.pull(SIDE_RIGHT, 0.5, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_TENSION, 0.5))
        );

        // Deeper pull increases tension.
        d.pull(SIDE_RIGHT, 0.9, 100);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 100),
            Some(expected_preset(PRESET_TENSION, 0.9))
        );

        // Releasing trigger emits one-shot OFF (no pulse, no 100/250 ms reminders).
        d.pull(SIDE_RIGHT, 0.0, 120);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 120), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 140), None);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 250), None);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 400), None);

        // Ammo decrement while pulled also triggers one-shot OFF (slingshot 0x04).
        d.item_by_code(SIDE_RIGHT, 0x04);
        d.ammo(SIDE_RIGHT, 5);
        d.pull(SIDE_RIGHT, 0.6, 500);
        d.pull(SIDE_RIGHT, 0.6, 580);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 580),
            Some(expected_preset(PRESET_TENSION, 0.6))
        );
        d.ammo(SIDE_RIGHT, 4);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 590), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 610), None);

        // Empty ammo -> no resistance.
        d.pull(SIDE_RIGHT, 0.0, 620);
        d.ammo(SIDE_RIGHT, 0);
        d.pull(SIDE_RIGHT, 0.8, 640);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 640), None);
    }

    #[test]
    fn oot_hookshot_aim_then_deep_fire_pulse_then_off() {
        let mut d = TriggerDirector::new();
        d.set_item_rules(OOT_RULES);
        d.item_by_code(SIDE_RIGHT, 0x05);
        d.pull(SIDE_RIGHT, 0.4, 0);
        d.pull(SIDE_RIGHT, 0.5, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_TWO_STAGE, AIM_TOOL_LEVEL))
        );

        // Deep squeeze >= 0.95 -> 150 ms IMPACT_PULSE -> one-shot OFF even while still held.
        d.pull(SIDE_RIGHT, 0.96, 100);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 100),
            Some(expected_preset(PRESET_IMPACT_PULSE, 1.0))
        );
        d.pull(SIDE_RIGHT, 1.0, 200);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 200), None);
        d.pull(SIDE_RIGHT, 1.0, 250);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 250), Some(OFF_BYTES));
        d.pull(SIDE_RIGHT, 1.0, 300);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 300), None);

        // Release below PULL_MIN rearms the Hookshot.
        d.pull(SIDE_RIGHT, 0.0, 320);
        d.pull(SIDE_RIGHT, 0.5, 340);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 340),
            Some(expected_preset(PRESET_TWO_STAGE, AIM_TOOL_LEVEL))
        );
    }

    #[test]
    fn oot_dins_fire_follows_rumble_and_releases_when_done() {
        let mut d = TriggerDirector::new();
        d.set_item_rules(OOT_RULES);
        d.item_by_code(SIDE_RIGHT, 0x0A);
        d.pull(SIDE_RIGHT, 0.8, 0);
        d.pull(SIDE_RIGHT, 0.8, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_ENGINE_ROUGH, SPELL_LEVEL))
        );

        // Rumble starts and peaks at 0.8, then drops to 0.01 (within 100 ms hysteresis -> 30% floor).
        d.game_rumble(0.8, 100);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 100), None); // 100% share = same level
        d.game_rumble(0.01, 120);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 120),
            Some(expected_preset(
                PRESET_ENGINE_ROUGH,
                SPELL_LEVEL * RUMBLE_FLOOR_SHARE
            ))
        );

        // Still active at +99 ms under 0.015.
        d.pull(SIDE_RIGHT, 0.8, 219);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 219), None);

        // At +100 ms under 0.015 -> rumble ends -> Din's Fire releases with one-shot OFF.
        d.pull(SIDE_RIGHT, 0.8, 220);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 220), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 240), None);
    }

    #[test]
    fn oot_hammer_windup_strike_pulse_and_quake_with_floor() {
        let mut d = TriggerDirector::new();
        d.set_item_rules(OOT_RULES);
        d.item_by_code(SIDE_RIGHT, 0x07);
        d.pull(SIDE_RIGHT, 0.8, 0);
        d.pull(SIDE_RIGHT, 0.8, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_HEAVY_LOAD, HEAVY_LOAD_LEVEL))
        );

        // Hammer strikes (rumble >= 0.06) -> 150 ms IMPACT_PULSE, then quake ENGINE_ROUGH.
        d.game_rumble(0.8, 100);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 100),
            Some(expected_preset(PRESET_IMPACT_PULSE, 1.0))
        );
        d.pull(SIDE_RIGHT, 0.8, 200);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 200), None);

        // After 150 ms pulse ends (at 250 ms), quake is active modulated by rumble (0.6/0.8 = 0.75).
        d.game_rumble(0.6, 250);
        d.pull(SIDE_RIGHT, 0.8, 250);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 250),
            Some(expected_preset(
                PRESET_ENGINE_ROUGH,
                HEAVY_QUAKE_LEVEL * 0.75
            ))
        );

        // Rumble drops under 0.015 -> holds 30% floor for 100 ms, then keeps quake until HEAVY_QUAKE_MIN_MS (550 ms), then one-shot OFF.
        d.game_rumble(0.0, 270);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 270),
            Some(expected_preset(
                PRESET_ENGINE_ROUGH,
                HEAVY_QUAKE_LEVEL * RUMBLE_FLOOR_SHARE
            ))
        );
        d.pull(SIDE_RIGHT, 0.8, 370);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 370),
            Some(expected_preset(PRESET_ENGINE_ROUGH, HEAVY_QUAKE_LEVEL))
        );
        d.pull(SIDE_RIGHT, 0.8, 550);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 550), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 570), None);
    }

    #[test]
    fn oot_hammer_quake_sustains_450ms_even_when_game_rumble_drops_immediately() {
        let mut d = TriggerDirector::new();
        d.set_item_rules(OOT_RULES);
        d.item_by_code(SIDE_RIGHT, 0x07);
        d.pull(SIDE_RIGHT, 0.8, 0);
        d.pull(SIDE_RIGHT, 0.8, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.40))
        );

        // Strike at 100 ms, then game rumble drops immediately at 110 ms.
        d.game_rumble(0.8, 100);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 100),
            Some(expected_preset(PRESET_IMPACT_PULSE, 1.0))
        );
        d.game_rumble(0.0, 110);
        d.pull(SIDE_RIGHT, 0.8, 250);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 250),
            Some(expected_preset(PRESET_ENGINE_ROUGH, HEAVY_QUAKE_LEVEL))
        );
        // Keep pulling every <=150 ms (below TRIGGER_TTL_MS); still within 450 ms window at 400 and 540 ms.
        d.pull(SIDE_RIGHT, 0.8, 400);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 400), None);
        d.pull(SIDE_RIGHT, 0.8, 540);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 540), None);
        // Past 450 ms window (100 + 450 = 550) -> releases to OFF.
        d.pull(SIDE_RIGHT, 0.8, 550);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 550), Some(OFF_BYTES));
    }

    #[test]
    fn item_chatter_under_80ms_ignored_and_mid_pull_switch_works() {
        let mut d = TriggerDirector::new();
        d.set_item_rules(OOT_RULES);
        d.item_by_code(SIDE_RIGHT, 0x05); // Hookshot
        d.pull(SIDE_RIGHT, 0.5, 0);
        d.pull(SIDE_RIGHT, 0.5, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_TWO_STAGE, AIM_TOOL_LEVEL))
        );

        // Flicker to Bow for 50 ms (< 80 ms) then back to Hookshot -> stays TWO_STAGE.
        d.item_by_code(SIDE_RIGHT, 0x1E);
        d.pull(SIDE_RIGHT, 0.5, 100);
        d.pull(SIDE_RIGHT, 0.5, 140);
        d.item_by_code(SIDE_RIGHT, 0x05);
        d.pull(SIDE_RIGHT, 0.5, 150);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 150), None);

        // Hold Bow for >= 80 ms mid-pull -> switches to TENSION (after 80 ms intent hold too).
        d.item_by_code(SIDE_RIGHT, 0x1E);
        d.pull(SIDE_RIGHT, 0.7, 200);
        d.pull(SIDE_RIGHT, 0.7, 280);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 280), None); // intent DRAW starts 80 ms hold
        d.pull(SIDE_RIGHT, 0.7, 360);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 360),
            Some(expected_preset(PRESET_TENSION, 0.7))
        );
    }

    #[test]
    fn gun_and_vehicle_items() {
        let mut d = TriggerDirector::new();
        d.item(SIDE_LEFT, ITEM_VEHICLE);
        d.item(SIDE_RIGHT, ITEM_GUN);
        d.ammo(SIDE_RIGHT, 3);
        d.pull(SIDE_LEFT, 0.8, 0);
        d.pull(SIDE_RIGHT, 0.8, 0);
        d.pull(SIDE_LEFT, 0.8, 80);
        d.pull(SIDE_RIGHT, 0.8, 80);

        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 80),
            Some(expected_preset(PRESET_BRAKE, 0.8))
        );
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.8))
        );

        // Gun hits 0 ammo -> EMPTY_SOFT for 150 ms -> one-shot OFF.
        d.ammo(SIDE_RIGHT, 0);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 90),
            Some(expected_preset(PRESET_EMPTY_SOFT, 1.0))
        );
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 240), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 260), None);

        // Vehicle on R2 uses THROTTLE.
        d.item(SIDE_RIGHT, ITEM_VEHICLE);
        d.pull(SIDE_RIGHT, 0.0, 270);
        d.pull(SIDE_RIGHT, 0.6, 350);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 350),
            Some(expected_preset(PRESET_THROTTLE, 0.6))
        );
    }

    #[test]
    fn direct_intent_timelines_and_rules() {
        // 1. DRAW -> FIRE -> one-shot OFF.
        let mut d = TriggerDirector::new();
        d.intent(SIDE_RIGHT, INTENT_DRAW, 0.7, 0);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 0),
            Some(expected_preset(PRESET_TENSION, 0.7))
        );
        d.intent(SIDE_RIGHT, INTENT_FIRE, 1.0, 20);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 20), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 40), None);

        // 2. AIM -> FIRE -> 150 ms IMPACT_PULSE -> one-shot OFF when AIM stopped.
        d.intent(SIDE_RIGHT, INTENT_AIM, 0.6, 100);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 100),
            Some(expected_preset(PRESET_TWO_STAGE, 0.6))
        );
        d.intent(SIDE_RIGHT, INTENT_FIRE, 1.0, 120);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 120),
            Some(expected_preset(PRESET_IMPACT_PULSE, 1.0))
        );
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 260), None);
        // At 271 ms (> 150 ms since last AIM at 100 ms, and >= 150 ms pulse) -> one-shot OFF.
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 271), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 290), None);

        // 3. AIM refreshed during pulse -> pulse returns to TWO_STAGE after 150 ms.
        d.intent(SIDE_RIGHT, INTENT_AIM, 0.6, 300);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 300),
            Some(expected_preset(PRESET_TWO_STAGE, 0.6))
        );
        d.intent(SIDE_RIGHT, INTENT_FIRE, 1.0, 320);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 320),
            Some(expected_preset(PRESET_IMPACT_PULSE, 1.0))
        );
        d.intent(SIDE_RIGHT, INTENT_AIM, 0.6, 400);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 400), None); // pulse still active
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 470),
            Some(expected_preset(PRESET_TWO_STAGE, 0.6))
        );

        // 4. Host silent > 150 ms -> one-shot OFF.
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 550), None);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 551), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 570), None);
    }

    #[test]
    fn charge_rumble_modulation_and_intent_chatter_and_menu_quiet() {
        let mut d = TriggerDirector::new();

        // CHARGE + game rumble modulation with 30% floor & 100 ms off-hysteresis.
        d.intent(SIDE_RIGHT, INTENT_CHARGE, 0.8, 0);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 0),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.8))
        );
        d.game_rumble(1.0, 20);
        d.intent(SIDE_RIGHT, INTENT_CHARGE, 0.8, 20);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 20), None); // 100% share
        d.game_rumble(0.01, 40);
        d.intent(SIDE_RIGHT, INTENT_CHARGE, 0.8, 40);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 40),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.8 * RUMBLE_FLOOR_SHARE))
        );
        // After 100 ms under 0.015, returns to unmodulated 0.8.
        d.intent(SIDE_RIGHT, INTENT_CHARGE, 0.8, 140);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 140),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.8))
        );

        // Sustained intent chatter < 80 ms does not switch; >= 80 ms switches.
        d.intent(SIDE_RIGHT, INTENT_THROTTLE, 0.8, 160);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 200), None);
        d.intent(SIDE_RIGHT, INTENT_CHARGE, 0.8, 210);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 210), None);
        d.intent(SIDE_RIGHT, INTENT_THROTTLE, 0.8, 220);
        d.intent(SIDE_RIGHT, INTENT_THROTTLE, 0.8, 300);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 300),
            Some(expected_preset(PRESET_THROTTLE, 0.8))
        );

        // Two sides independent: L2 active simultaneously with R2.
        d.intent(SIDE_LEFT, INTENT_BRAKE, 0.5, 300);
        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 300),
            Some(expected_preset(PRESET_BRAKE, 0.5))
        );

        // MENU releases BOTH sides immediately and ignores events until non-quiet intent.
        d.intent(SIDE_RIGHT, INTENT_MENU, 0.0, 320);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 320), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 320), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 330), None);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 330), None);

        // Repeated MENU or events while in MENU/QUIET are ignored.
        d.intent(SIDE_RIGHT, INTENT_IMPACT, 1.0, 340);
        d.intent(SIDE_RIGHT, INTENT_QUIET, 0.0, 350);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 350), None);

        // Exiting quiet mode via NONE allows events again.
        d.intent(SIDE_RIGHT, INTENT_NONE, 0.0, 360);
        d.intent(SIDE_RIGHT, INTENT_IMPACT, 1.0, 360);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 360),
            Some(expected_preset(PRESET_IMPACT_PULSE, 1.0))
        );

        // Keep unused preset constants referenced cleanly in test module if needed.
        let _ = (
            PRESET_ABS_BRAKE,
            PRESET_AUTO_FIRE,
            PRESET_CRISP_SHOT,
            PRESET_JAMMED,
            PRESET_WHEELSPIN,
        );
    }

    #[test]
    fn intent_knock_feedback_duration_and_quiet_gate() {
        let mut d = TriggerDirector::new();

        // KNOCK emits feedback (not vibration) and releases after KNOCK_MS (50 ms).
        d.intent(SIDE_LEFT, INTENT_KNOCK, 0.6, 100);
        let out = tick_opt(&mut d, SIDE_LEFT, 100).unwrap();
        assert_eq!(out[0], DualSenseTriggerEffect::MODE_FEEDBACK);
        assert_ne!(out[0], DualSenseTriggerEffect::MODE_VIBRATION);
        assert_eq!(out, expected_preset(PRESET_KNOCK, 0.6));
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 149), None);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 150), Some(OFF_BYTES));

        // KNOCK overlays sustained CHARGE and restores it after 50 ms.
        d.intent(SIDE_LEFT, INTENT_CHARGE, 0.8, 200);
        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 200),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.8))
        );
        d.intent(SIDE_LEFT, INTENT_KNOCK, 1.0, 210);
        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 210),
            Some(expected_preset(PRESET_KNOCK, 1.0))
        );
        d.intent(SIDE_LEFT, INTENT_CHARGE, 0.8, 259);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 259), None);
        d.intent(SIDE_LEFT, INTENT_CHARGE, 0.8, 260);
        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 260),
            Some(expected_preset(PRESET_HEAVY_LOAD, 0.8))
        );

        // MENU / QUIET blocks KNOCK.
        d.intent(SIDE_LEFT, INTENT_MENU, 0.0, 270);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 270), Some(OFF_BYTES));
        d.intent(SIDE_LEFT, INTENT_KNOCK, 1.0, 280);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 280), None);
        d.intent(SIDE_LEFT, INTENT_QUIET, 0.0, 290);
        d.intent(SIDE_LEFT, INTENT_KNOCK, 1.0, 300);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 300), None);
    }

    #[test]
    fn kart_item_drives_dualsense_and_xbox_with_strength_and_exit_off() {
        let mut d = TriggerDirector::new();
        assert_eq!(d.set_item_rules("0x99 = KART\n100 = 7\n"), 2);

        d.item_by_code(SIDE_LEFT, 0x99);
        d.item_by_code(SIDE_RIGHT, 100);
        d.pull(SIDE_LEFT, 0.0, 0);
        d.pull(SIDE_RIGHT, 0.0, 0);
        d.racing(0.0, 1, true, 0);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 50), None);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 50), None);

        // After 80 ms hold, ITEM_KART becomes active on both sides.
        d.pull(SIDE_LEFT, 0.0, 80);
        d.pull(SIDE_RIGHT, 0.0, 80);
        d.racing(0.0, 1, true, 80);
        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 80),
            Some(DualSenseTriggerEffect::weapon("l2", 3, 5, 4).data)
        );
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(DualSenseTriggerEffect::weapon("r2", 3, 5, 5).data)
        );
        assert_eq!(d.tick_xbox(SIDE_LEFT, 80), None);
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 80), None);

        // Hold R2 with full steer + accel=1 -> drift strength 3, Xbox = 25 * 655.
        d.pull(SIDE_RIGHT, 1.0, 120);
        d.racing(1.0, 1, true, 120);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 120),
            Some(DualSenseTriggerEffect::feedback("drift", 4, 3).data)
        );
        let x1 = d.tick_xbox(SIDE_RIGHT, 120).unwrap();
        assert_eq!(x1 % 655, 0);
        assert_eq!(x1, 25 * 655);
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 130), None);

        // Advance 0.8 s -> tier 1 bumps strength to 4, Xbox = 30 * 655.
        for step in 1..=8 {
            d.racing(1.0, 1, true, 120 + step * 100);
        }
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 920),
            Some(DualSenseTriggerEffect::feedback("drift", 4, 4).data)
        );
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 920), Some(30 * 655));

        // 50 % strength scales both DualSense and Xbox.
        d.set_strength_percent(50);
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 960),
            Some(DualSenseTriggerEffect::feedback("drift", 4, 2).data)
        );
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 960), Some(15 * 655));

        // Leaving race emits Off immediately (even < 33 ms) and Xbox returns to 0.
        d.racing(1.0, 1, false, 965);
        assert_eq!(tick_opt(&mut d, SIDE_LEFT, 965), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 965), Some(OFF_BYTES));
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 965), Some(0));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 980), None);
    }

    #[test]
    fn kart_side_does_not_affect_non_kart_side() {
        let mut d = TriggerDirector::new();
        d.item(SIDE_LEFT, ITEM_BOW);
        d.item(SIDE_RIGHT, ITEM_KART);
        d.pull(SIDE_LEFT, 0.6, 0);
        d.pull(SIDE_RIGHT, 0.0, 0);
        d.racing(0.0, 1, true, 0);

        d.pull(SIDE_LEFT, 0.6, 80);
        d.pull(SIDE_RIGHT, 0.0, 80);
        d.racing(0.0, 1, true, 80);

        // Left side keeps existing ITEM_BOW preset behavior and never outputs Xbox kart levels.
        assert_eq!(
            tick_opt(&mut d, SIDE_LEFT, 80),
            Some(expected_preset(PRESET_TENSION, 0.6))
        );
        assert_eq!(d.tick_xbox(SIDE_LEFT, 80), None);

        // Right side runs KartTrigger.
        assert_eq!(
            tick_opt(&mut d, SIDE_RIGHT, 80),
            Some(DualSenseTriggerEffect::weapon("r2", 3, 5, 5).data)
        );

        // Switching right side back to ITEM_NONE emits one-shot OFF after 80 ms hold.
        d.item(SIDE_RIGHT, ITEM_NONE);
        d.pull(SIDE_RIGHT, 0.0, 100);
        d.pull(SIDE_RIGHT, 0.0, 180);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 180), Some(OFF_BYTES));
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 200), None);
    }

    #[test]
    fn kart_steady_without_override_emits_no_extra_packets() {
        let mut d = TriggerDirector::new();
        d.item(SIDE_LEFT, ITEM_KART);
        d.item(SIDE_RIGHT, ITEM_KART);

        let mut t = 0u32;
        let mut init_l = 0usize;
        let mut init_r = 0usize;
        while t < 200 {
            d.pull(SIDE_LEFT, 0.0, t);
            d.pull(SIDE_RIGHT, 0.0, t);
            d.racing(0.0, 1, true, t);
            init_l += tick_opt(&mut d, SIDE_LEFT, t).is_some() as usize;
            init_r += tick_opt(&mut d, SIDE_RIGHT, t).is_some() as usize;
            t += 5;
        }
        assert_eq!(init_l, 1);
        assert_eq!(init_r, 1);

        // No override and redundant non-external owner call: zero extra packets over 5 s.
        assert!(d.set_trigger_external(SIDE_LEFT, false));
        assert!(d.set_trigger_external(SIDE_RIGHT, false));
        let mut extra_l = 0usize;
        let mut extra_r = 0usize;
        while t < 5200 {
            d.pull(SIDE_LEFT, 0.0, t);
            d.pull(SIDE_RIGHT, 0.0, t);
            d.racing(0.0, 1, true, t);
            extra_l += tick_opt(&mut d, SIDE_LEFT, t).is_some() as usize;
            extra_r += tick_opt(&mut d, SIDE_RIGHT, t).is_some() as usize;
            t += 5;
        }
        assert_eq!(extra_l, 0);
        assert_eq!(extra_r, 0);

        // Overriding L2 only re-emits L2 once afterwards and sends zero packets on R2.
        d.intent(SIDE_LEFT, INTENT_BRAKE, 0.9, t);
        assert!(tick_opt(&mut d, SIDE_LEFT, t).is_some());
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, t), None);
        t += 50;
        d.intent(SIDE_LEFT, INTENT_NONE, 0.0, t);
        let mut restore_l = 0usize;
        let mut restore_r = 0usize;
        for _ in 0..100 {
            d.pull(SIDE_LEFT, 0.0, t);
            d.pull(SIDE_RIGHT, 0.0, t);
            d.racing(0.0, 1, true, t);
            restore_l += tick_opt(&mut d, SIDE_LEFT, t).is_some() as usize;
            restore_r += tick_opt(&mut d, SIDE_RIGHT, t).is_some() as usize;
            t += 5;
        }
        assert_eq!(restore_l, 1);
        assert_eq!(restore_r, 0);
    }

    #[test]
    fn kart_xbox_emits_zero_once_on_item_exit_and_direct_override() {
        // 1. Leaving ITEM_KART emits Some(0) once, then None.
        let mut d = TriggerDirector::new();
        d.item(SIDE_RIGHT, ITEM_KART);
        d.pull(SIDE_RIGHT, 1.0, 0);
        d.racing(1.0, 1, true, 0);
        d.pull(SIDE_RIGHT, 1.0, 80);
        d.racing(1.0, 1, true, 80);
        assert!(d.tick_xbox(SIDE_RIGHT, 80).unwrap() > 0);
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 85), None);

        d.item(SIDE_RIGHT, ITEM_BOW);
        d.pull(SIDE_RIGHT, 1.0, 100);
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 100), None);
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 180), Some(0));
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 185), None);
        assert_eq!(d.tick_xbox(SIDE_RIGHT, 300), None);

        // 2. Direct intent override while in ITEM_KART emits Some(0) once, then None.
        let mut d2 = TriggerDirector::new();
        d2.item(SIDE_RIGHT, ITEM_KART);
        d2.pull(SIDE_RIGHT, 1.0, 0);
        d2.racing(1.0, 1, true, 0);
        d2.pull(SIDE_RIGHT, 1.0, 80);
        d2.racing(1.0, 1, true, 80);
        assert!(d2.tick_xbox(SIDE_RIGHT, 80).unwrap() > 0);

        d2.intent(SIDE_RIGHT, INTENT_BRAKE, 0.8, 100);
        assert_eq!(d2.tick_xbox(SIDE_RIGHT, 100), Some(0));
        assert_eq!(d2.tick_xbox(SIDE_RIGHT, 105), None);
        assert_eq!(d2.tick_xbox(SIDE_RIGHT, 200), None);
    }

    #[test]
    fn leaving_kart_for_bow_releases_kart_force_once() {
        let mut d = TriggerDirector::new();
        d.item(SIDE_RIGHT, ITEM_KART);
        d.pull(SIDE_RIGHT, 0.0, 0);
        d.racing(0.0, 1, true, 0);
        d.pull(SIDE_RIGHT, 0.0, 80);
        d.racing(0.0, 1, true, 80);
        let kart_out = tick_opt(&mut d, SIDE_RIGHT, 80).unwrap();
        assert_ne!(kart_out, OFF_BYTES);

        // Switch from kart to bow without pulling: releases with OFF_BYTES exactly once.
        d.item(SIDE_RIGHT, ITEM_BOW);
        d.pull(SIDE_RIGHT, 0.0, 100);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 100), None);
        d.pull(SIDE_RIGHT, 0.0, 180);
        assert_eq!(tick_opt(&mut d, SIDE_RIGHT, 180), Some(OFF_BYTES));
        for step in 1..=20 {
            let t = 180 + step * 50;
            d.pull(SIDE_RIGHT, 0.0, t);
            assert_eq!(tick_opt(&mut d, SIDE_RIGHT, t), None);
        }
    }
}
