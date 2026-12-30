//! Kart racing adaptive trigger state machine (pure logic, no I/O, no heap allocation).
//!
//! Drives L2 (`side = 0`, item notch) and R2 (`side = 1`, hop notch / drift tension with
//! Mini, Super, and Ultra Turbo charge tiers), collision jolts from game rumble spikes,
//! and quantized Xbox impulse-trigger levels. All functions take an explicit `now_ms`.

use super::trigger_effect::DualSenseTriggerEffect;

pub const SIDE_LEFT: usize = 0;
pub const SIDE_RIGHT: usize = 1;

/// Hysteresis thresholds on 0..=255 trigger travel (shared by L2 and R2).
pub const PRESS: u8 = 128;
pub const RELEASE: u8 = 112;

/// Steering magnitude deadzone where drift base tension starts ramping (`1 -> 3`).
pub const DRIFT_TENSION_DEADZONE: f32 = 0.25;
/// Steering magnitude where drift turbo charge runs at `1.0x` (below runs at `0.5x`).
pub const DRIFT_ENGAGE_STEER: f32 = 0.35;
/// Drift charge tiers in seconds: Mini (0.8 s), Super (2.0 s), Ultra (3.8 s).
pub const DRIFT_TIER_S: [f32; 3] = [0.8, 2.0, 3.8];
/// Internal half-millisecond thresholds matching `DRIFT_TIER_S` without float drift.
const DRIFT_TIER_HALF_MS: [u64; 3] = [1_600, 4_000, 7_600];
/// Maximum drift feedback strength after adding tier bonuses.
pub const DRIFT_MAX_STRENGTH: i32 = 4;
/// Feedback start zone while drifting.
pub const DRIFT_START_ZONE: i32 = 4;

/// Rumble threshold and hold window when `accel == -1` (unknown throttle).
pub const RUMBLE_MOVE_THRESH: f32 = 0.05;
pub const RUMBLE_MOVE_HOLD_MS: u32 = 300;

/// EMA time constant (seconds) on game rumble amplitude for collision spike detection.
pub const EMA_TAU_S: f32 = 0.5;
/// Collision spike thresholds: absolute amplitude and jump above EMA.
pub const IMPACT_AMP_MIN: f32 = 0.45;
pub const IMPACT_DELTA_MIN: f32 = 0.25;
/// Minimum time between collision jolts (ms).
pub const IMPACT_COOLDOWN_MS: u32 = 1_200;
/// Duration of one collision jolt overlay (ms).
pub const IMPACT_PULSE_MS: u32 = 100;

/// Cooldown between host-reported collision jolts (ms).
pub const HOST_IMPACT_COOLDOWN_MS: u32 = 300;
/// Game-reported tiers: one R2 jolt per tier reached, stronger each time (`1..=8`).
pub const TIER_JOLT_AMP: [i32; 3] = [4, 6, 8];
pub const TIER_JOLT_HZ: i32 = 40;
pub const TIER_JOLT_MS: u32 = 60;
/// Xbox R2 impulse for each tier jolt.
pub const XBOX_R2_TIER: [f32; 3] = [0.20, 0.32, 0.45];

/// Minimum spacing between consecutive non-Off commands on a side (ms).
pub const MIN_SEND_GAP_MS: u32 = 33;
/// Silence timeout without a new `update` before releasing both sides to Off (ms).
pub const WATCHDOG_MS: u32 = 350;

/// Xbox impulse trigger quantization step (`100 * 655 = 65_500 <= u16::MAX`).
pub const XBOX_STEP: u16 = 655;
pub const XBOX_R2_DRIFT_BASE: f32 = 0.15;
pub const XBOX_R2_DRIFT_SPAN: f32 = 0.15;
pub const XBOX_R2_IMPACT: f32 = 0.45;
pub const XBOX_L2_IMPACT: f32 = 0.30;

/// Default DualSense commands at 100 % strength.
pub const R2_RELEASED_CMD: KartCmd = KartCmd::Weapon {
    start: 3,
    end: 5,
    strength: 5,
};
pub const L2_RELEASED_CMD: KartCmd = KartCmd::Weapon {
    start: 3,
    end: 5,
    strength: 4,
};
pub const L2_HELD_CMD: KartCmd = KartCmd::Feedback {
    start: 6,
    strength: 1,
};
pub const R2_HELD_IDLE_CMD: KartCmd = KartCmd::Feedback {
    start: 6,
    strength: 1,
};
pub const IMPACT_CMD: KartCmd = KartCmd::Vibration {
    start: 4,
    amp: 4,
    freq: 30,
};

/// R2 while drifting with game-reported tiers: light and constant.
pub const R2_REPORTED_CMD: KartCmd = KartCmd::Feedback {
    start: 2,
    strength: 1,
};

/// Trigger command produced by `KartTrigger` for one side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KartCmd {
    Off,
    Weapon { start: i32, end: i32, strength: i32 },
    Feedback { start: i32, strength: i32 },
    Vibration { start: i32, amp: i32, freq: i32 },
}

impl KartCmd {
    /// Applies global trigger strength percentage (`1..=100`).
    /// Non-Off force/amplitude stays at least 1; `Off` stays `Off`.
    pub fn scaled(self, strength_percent: i32) -> Self {
        let pct = strength_percent.clamp(1, 100) as f32 / 100.0;
        let scale = |v: i32| ((v as f32 * pct).round() as i32).clamp(1, 8);
        match self {
            KartCmd::Off => KartCmd::Off,
            KartCmd::Weapon {
                start,
                end,
                strength,
            } => KartCmd::Weapon {
                start,
                end,
                strength: scale(strength),
            },
            KartCmd::Feedback { start, strength } => KartCmd::Feedback {
                start,
                strength: scale(strength),
            },
            KartCmd::Vibration { start, amp, freq } => KartCmd::Vibration {
                start,
                amp: scale(amp),
                freq,
            },
        }
    }

    /// Encodes this command into the 11-byte DualSense trigger payload.
    pub fn to_bytes(self) -> [u8; DualSenseTriggerEffect::SIZE] {
        match self {
            KartCmd::Off => [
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
            ],
            KartCmd::Weapon {
                start,
                end,
                strength,
            } => DualSenseTriggerEffect::weapon("kart_w", start, end, strength).data,
            KartCmd::Feedback { start, strength } => {
                DualSenseTriggerEffect::feedback("kart_f", start, strength).data
            }
            KartCmd::Vibration { start, amp, freq } => {
                DualSenseTriggerEffect::vibration("kart_v", start, amp, freq).data
            }
        }
    }
}

/// Converts a normalized `0.0..=1.0` Xbox trigger level to a `u16` multiple of `XBOX_STEP` (655).
#[inline]
pub fn quantize_xbox(level01: f32) -> u16 {
    if !level01.is_finite() || level01 <= 0.0 {
        return 0;
    }
    let step = (level01.clamp(0.0, 1.0) * 100.0).round() as u16;
    step * XBOX_STEP
}

#[inline]
fn update_held(held: bool, value: u8) -> bool {
    if held {
        value >= RELEASE
    } else {
        value >= PRESS
    }
}

#[inline]
fn drift_base_strength(abs_steer: f32) -> i32 {
    let t = ((abs_steer - DRIFT_TENSION_DEADZONE) / (1.0 - DRIFT_TENSION_DEADZONE)).clamp(0.0, 1.0);
    (1.0 + 2.0 * t).round() as i32
}

#[inline]
fn drift_tier(charge_half_ms: u64) -> i32 {
    if charge_half_ms >= DRIFT_TIER_HALF_MS[2] {
        3
    } else if charge_half_ms >= DRIFT_TIER_HALF_MS[1] {
        2
    } else if charge_half_ms >= DRIFT_TIER_HALF_MS[0] {
        1
    } else {
        0
    }
}

/// State machine driving DualSense and Xbox triggers during kart racing.
#[derive(Debug, Clone)]
pub struct KartTrigger {
    strength_percent: i32,
    held: [bool; 2],
    last_steer: f32,
    drifting: bool,
    drift_charge_half_ms: u64,
    external_drift_tier: Option<i32>,
    tier_jolt: Option<(i32, u32)>,
    host_impacts: bool,
    last_rumble_move_ms: Option<u32>,
    rumble_ema: f32,
    ema_initialized: bool,
    impact_until_ms: Option<u32>,
    impact_cooldown_until_ms: Option<u32>,
    impact_sides: [bool; 2],
    desired: [KartCmd; 2],
    desired_xbox: [f32; 2],
    last_sent: [Option<KartCmd>; 2],
    last_sent_ms: [Option<u32>; 2],
    last_xbox_sent: [Option<u16>; 2],
    last_update_ms: Option<u32>,
    last_seen_ms: Option<u32>,
}

impl Default for KartTrigger {
    fn default() -> Self {
        Self::new()
    }
}

impl KartTrigger {
    /// Creates a new idle kart trigger state machine at 100 % strength.
    pub fn new() -> Self {
        Self {
            strength_percent: 100,
            held: [false, false],
            last_steer: 0.0,
            drifting: false,
            drift_charge_half_ms: 0,
            external_drift_tier: None,
            tier_jolt: None,
            host_impacts: false,
            last_rumble_move_ms: None,
            rumble_ema: 0.0,
            ema_initialized: false,
            impact_until_ms: None,
            impact_cooldown_until_ms: None,
            impact_sides: [false, false],
            desired: [KartCmd::Off, KartCmd::Off],
            desired_xbox: [0.0, 0.0],
            last_sent: [Some(KartCmd::Off), Some(KartCmd::Off)],
            last_sent_ms: [None, None],
            last_xbox_sent: [Some(0), Some(0)],
            last_update_ms: None,
            last_seen_ms: None,
        }
    }

    /// Sets global trigger strength in percent (`1..=100`).
    pub fn set_strength_percent(&mut self, percent: i32) {
        self.strength_percent = percent.clamp(1, 100);
    }

    /// Sets the game-reported drift charge tier.
    /// `-1` (or any negative value) restores the internal timer.
    /// `0..=3` selects game-reported mode and disables the timer (`> 3` clamps to `3`).
    /// Reporting a non-negative tier while not drifting is treated as `0`.
    pub fn set_drift_tier(&mut self, level: i32) {
        if level < 0 {
            self.external_drift_tier = None;
        } else {
            let tier = if self.drifting { level.min(3) } else { 0 };
            if tier > self.external_drift_tier.unwrap_or(0) {
                let now = self.last_seen_ms.unwrap_or(0);
                self.tier_jolt = Some((tier, now.wrapping_add(TIER_JOLT_MS)));
            }
            self.external_drift_tier = Some(tier);
            if self.drifting {
                self.drift_charge_half_ms = 0;
            }
        }
        if self.drifting {
            self.recompute_outputs();
        }
    }

    /// Collision source: `level < 0` guesses from rumble (default), `0` means the game reports
    /// collisions (no guessing), `> 0` also jolts every held trigger now.
    pub fn set_impact(&mut self, level: i32) {
        self.host_impacts = level >= 0;
        let (Some(now), true, true) = (self.last_seen_ms, level > 0, self.last_update_ms.is_some())
        else {
            return;
        };
        let cooling = self
            .impact_cooldown_until_ms
            .is_some_and(|until| (until.wrapping_sub(now) as i32) > 0);
        if !cooling && (self.held[SIDE_LEFT] || self.held[SIDE_RIGHT]) {
            self.impact_until_ms = Some(now.wrapping_add(IMPACT_PULSE_MS));
            self.impact_cooldown_until_ms = Some(now.wrapping_add(HOST_IMPACT_COOLDOWN_MS));
            self.impact_sides = self.held;
            self.recompute_outputs();
        }
    }

    /// Clears race, drift, EMA, and collision state and schedules immediate Off on both sides.
    /// `last_sent` and `last_xbox_sent` are preserved so the next tick emits Off once.
    /// Game-reported drift mode is preserved with tier reset to `0`.
    pub fn reset(&mut self) {
        self.held = [false, false];
        self.last_steer = 0.0;
        self.drifting = false;
        self.drift_charge_half_ms = 0;
        if self.external_drift_tier.is_some() {
            self.external_drift_tier = Some(0);
        }
        self.tier_jolt = None;
        self.last_rumble_move_ms = None;
        self.rumble_ema = 0.0;
        self.ema_initialized = false;
        self.impact_until_ms = None;
        self.impact_cooldown_until_ms = None;
        self.impact_sides = [false, false];
        self.desired = [KartCmd::Off, KartCmd::Off];
        self.desired_xbox = [0.0, 0.0];
        self.last_update_ms = None;
    }

    /// Records that `side` was already released externally (e.g., quiet mode).
    pub(crate) fn mark_sent_off(&mut self, side: u8) {
        if let Some(slot) = self.last_sent.get_mut(side as usize) {
            *slot = Some(KartCmd::Off);
        }
    }

    /// Forgets the last sent DualSense command for `side` so the next tick re-emits
    /// the current kart command (e.g. after a non-kart payload or external ownership).
    pub(crate) fn forget_last_sent(&mut self, side: u8) {
        let idx = side as usize;
        if idx < 2 {
            self.last_sent[idx] = None;
            self.last_sent_ms[idx] = None;
        }
    }

    /// Emits `Some(0)` once if `side` previously sent a non-zero Xbox level.
    pub(crate) fn force_xbox_off(&mut self, side: u8) -> Option<u16> {
        let idx = side as usize;
        if idx >= 2 {
            return None;
        }
        if self.last_xbox_sent[idx] != Some(0) {
            self.last_xbox_sent[idx] = Some(0);
            Some(0)
        } else {
            None
        }
    }

    fn tick_clock(&mut self, now_ms: u32) -> u32 {
        let now_ms = match self.last_seen_ms {
            Some(prev) if (now_ms.wrapping_sub(prev) as i32) < 0 => prev,
            _ => now_ms,
        };
        self.last_seen_ms = Some(now_ms);
        now_ms
    }

    fn recompute_outputs(&mut self) {
        // L2: item notch when released, light hold otherwise, jolt overlay on collision.
        let l2_impact = self.impact_sides[SIDE_LEFT] && self.held[SIDE_LEFT];
        self.desired[SIDE_LEFT] = if l2_impact {
            IMPACT_CMD
        } else if self.held[SIDE_LEFT] {
            L2_HELD_CMD
        } else {
            L2_RELEASED_CMD
        };
        self.desired_xbox[SIDE_LEFT] = if l2_impact { XBOX_L2_IMPACT } else { 0.0 };

        // R2: hop notch when released, drift feedback by steer + tier while moving, jolt overlay.
        let r2_impact = self.impact_sides[SIDE_RIGHT] && self.held[SIDE_RIGHT];
        let drift_strength = if self.drifting {
            let base = drift_base_strength(self.last_steer.abs());
            let tier = self
                .external_drift_tier
                .unwrap_or_else(|| drift_tier(self.drift_charge_half_ms));
            (base + tier).clamp(1, DRIFT_MAX_STRENGTH)
        } else {
            1
        };

        let jolt = self
            .tier_jolt
            .map(|(tier, _)| (tier.clamp(1, 3) - 1) as usize);
        self.desired[SIDE_RIGHT] = if r2_impact {
            IMPACT_CMD
        } else if let Some(i) = jolt {
            KartCmd::Vibration {
                start: 2,
                amp: TIER_JOLT_AMP[i],
                freq: TIER_JOLT_HZ,
            }
        } else if self.drifting && self.external_drift_tier.is_some() {
            R2_REPORTED_CMD
        } else if self.drifting {
            KartCmd::Feedback {
                start: DRIFT_START_ZONE,
                strength: drift_strength,
            }
        } else if self.held[SIDE_RIGHT] {
            R2_HELD_IDLE_CMD
        } else {
            R2_RELEASED_CMD
        };

        self.desired_xbox[SIDE_RIGHT] = if r2_impact {
            XBOX_R2_IMPACT
        } else if let Some(i) = jolt {
            XBOX_R2_TIER[i]
        } else if self.drifting && self.external_drift_tier.is_some() {
            0.0
        } else if self.drifting {
            XBOX_R2_DRIFT_BASE + XBOX_R2_DRIFT_SPAN * ((drift_strength - 1) as f32) / 3.0
        } else {
            0.0
        };
    }

    fn advance_timers(&mut self, now_ms: u32) {
        if let Some(last_upd) = self.last_update_ms {
            if now_ms.wrapping_sub(last_upd) > WATCHDOG_MS {
                self.reset();
                return;
            }
        }

        if let Some((_, until)) = self.tier_jolt {
            if (now_ms.wrapping_sub(until) as i32) >= 0 {
                self.tier_jolt = None;
                self.recompute_outputs();
            }
        }

        if let Some(until) = self.impact_until_ms {
            if (now_ms.wrapping_sub(until) as i32) >= 0 {
                self.impact_until_ms = None;
                self.impact_sides = [false, false];
                self.recompute_outputs();
            }
        }
    }

    /// Feeds one polling sample into the state machine.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        l2: u8,
        r2: u8,
        steer: f32,
        accel: i8,
        in_race: bool,
        rumble_amp: f32,
        now_ms: u32,
    ) {
        let now_ms = self.tick_clock(now_ms);
        if !in_race {
            self.reset();
            return;
        }

        let dt_ms = self
            .last_update_ms
            .map(|prev| now_ms.wrapping_sub(prev))
            .unwrap_or(0);
        self.last_update_ms = Some(now_ms);

        let steer = if steer.is_finite() {
            steer.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.last_steer = steer;

        let amp = if rumble_amp.is_finite() {
            rumble_amp.clamp(0.0, 1.0)
        } else {
            0.0
        };

        // Trigger hysteresis.
        self.held[SIDE_LEFT] = update_held(self.held[SIDE_LEFT], l2);
        self.held[SIDE_RIGHT] = update_held(self.held[SIDE_RIGHT], r2);

        // Expire finished jolt before checking for a new collision.
        if let Some(until) = self.impact_until_ms {
            if (now_ms.wrapping_sub(until) as i32) >= 0 {
                self.impact_until_ms = None;
                self.impact_sides = [false, false];
            }
        }
        // Cancel jolt immediately on a side that was released.
        for side in 0..2 {
            if !self.held[side] {
                self.impact_sides[side] = false;
            }
        }

        // Track recent rumble for unknown-throttle moving check.
        if amp > RUMBLE_MOVE_THRESH {
            self.last_rumble_move_ms = Some(now_ms);
        }

        let running = match accel {
            1 => true,
            0 => false,
            _ => self
                .last_rumble_move_ms
                .is_some_and(|t| now_ms.wrapping_sub(t) <= RUMBLE_MOVE_HOLD_MS),
        };

        // Collision spike detection against pre-update EMA.
        if !self.ema_initialized {
            self.rumble_ema = amp;
            self.ema_initialized = true;
        } else {
            let in_cooldown = self
                .impact_cooldown_until_ms
                .is_some_and(|until| (until.wrapping_sub(now_ms) as i32) > 0);
            if !self.host_impacts
                && !in_cooldown
                && amp >= IMPACT_AMP_MIN
                && (amp - self.rumble_ema) >= IMPACT_DELTA_MIN
            {
                self.impact_until_ms = Some(now_ms.wrapping_add(IMPACT_PULSE_MS));
                self.impact_cooldown_until_ms = Some(now_ms.wrapping_add(IMPACT_COOLDOWN_MS));
                self.impact_sides = self.held;
            }

            let dt_s = dt_ms as f32 / 1_000.0;
            if dt_s > 0.0 {
                let alpha = 1.0 - (-dt_s / EMA_TAU_S).exp();
                self.rumble_ema += alpha * (amp - self.rumble_ema);
            }
        }

        // Drift state and turbo charge accumulation.
        let now_drifting = self.held[SIDE_RIGHT] && running;
        if now_drifting {
            if !self.drifting {
                self.drifting = true;
                self.drift_charge_half_ms = 0;
                if self.external_drift_tier.is_some() {
                    self.external_drift_tier = Some(0);
                }
            } else if self.external_drift_tier.is_none() {
                let mult = if steer.abs() >= DRIFT_ENGAGE_STEER {
                    2
                } else {
                    1
                };
                self.drift_charge_half_ms = self
                    .drift_charge_half_ms
                    .saturating_add(dt_ms as u64 * mult);
            }
        } else {
            self.drifting = false;
            self.tier_jolt = None;
            self.drift_charge_half_ms = 0;
            if self.external_drift_tier.is_some() {
                self.external_drift_tier = Some(0);
            }
        }

        self.recompute_outputs();
    }

    /// Returns the next scaled `KartCmd` to send for `side` (`0 = L2`, `1 = R2`), if any.
    /// `Off` bypasses `MIN_SEND_GAP_MS`; unchanged commands are suppressed.
    pub fn tick_cmd(&mut self, side: u8, now_ms: u32) -> Option<KartCmd> {
        let idx = side as usize;
        if idx >= 2 {
            return None;
        }
        let now_ms = self.tick_clock(now_ms);
        self.advance_timers(now_ms);

        let cmd = self.desired[idx].scaled(self.strength_percent);
        if self.last_sent[idx] == Some(cmd) {
            return None;
        }

        if cmd != KartCmd::Off {
            if let Some(last_ms) = self.last_sent_ms[idx] {
                if now_ms.wrapping_sub(last_ms) < MIN_SEND_GAP_MS {
                    return None;
                }
            }
        }

        self.last_sent[idx] = Some(cmd);
        self.last_sent_ms[idx] = Some(now_ms);
        Some(cmd)
    }

    /// Writes the 11-byte DualSense payload for `side` when a new command should be sent.
    pub fn tick_bytes(
        &mut self,
        side: u8,
        now_ms: u32,
        out: &mut [u8; DualSenseTriggerEffect::SIZE],
    ) -> bool {
        if let Some(cmd) = self.tick_cmd(side, now_ms) {
            *out = cmd.to_bytes();
            true
        } else {
            false
        }
    }

    /// Returns the next scaled Xbox trigger level (multiple of 655) for `side` when changed.
    pub fn tick_xbox(&mut self, side: u8, now_ms: u32) -> Option<u16> {
        let idx = side as usize;
        if idx >= 2 {
            return None;
        }
        let now_ms = self.tick_clock(now_ms);
        self.advance_timers(now_ms);

        let pct = self.strength_percent.clamp(1, 100) as f32 / 100.0;
        let level = quantize_xbox(self.desired_xbox[idx] * pct);
        if self.last_xbox_sent[idx] == Some(level) {
            return None;
        }
        self.last_xbox_sent[idx] = Some(level);
        Some(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hysteresis_prevents_chatter_between_release_and_press() {
        let mut k = KartTrigger::new();
        // Released notches first.
        k.update(0, 0, 0.0, 1, true, 0.0, 0);
        assert_eq!(k.tick_cmd(0, 0), Some(L2_RELEASED_CMD));
        assert_eq!(k.tick_cmd(1, 0), Some(R2_RELEASED_CMD));

        // Pull both to 130 (>= PRESS=128) -> enters held state.
        k.update(130, 130, 0.0, 0, true, 0.0, 50);
        assert_eq!(k.tick_cmd(0, 50), Some(L2_HELD_CMD));
        assert_eq!(k.tick_cmd(1, 50), Some(R2_HELD_IDLE_CMD));

        // Oscillate between 115 and 127 (>= RELEASE=112) -> never flips back.
        for (i, val) in [115u8, 127, 112, 120, 118, 126].iter().enumerate() {
            let t = 100 + (i as u32) * 50;
            k.update(*val, *val, 0.0, 0, true, 0.0, t);
            assert_eq!(k.tick_cmd(0, t), None);
            assert_eq!(k.tick_cmd(1, t), None);
        }

        // Drop below RELEASE (111) -> returns to released notch.
        k.update(111, 111, 0.0, 0, true, 0.0, 500);
        assert_eq!(k.tick_cmd(0, 500), Some(L2_RELEASED_CMD));
        assert_eq!(k.tick_cmd(1, 500), Some(R2_RELEASED_CMD));
    }

    #[test]
    fn no_false_drift_when_not_moving() {
        let mut k = KartTrigger::new();
        k.update(0, 255, 1.0, 0, true, 0.0, 0);
        assert_eq!(k.tick_cmd(1, 0), Some(R2_HELD_IDLE_CMD));
        // Stay held for 5 seconds with full steer and accel=0 -> never ramps.
        for step in 1..=50 {
            let t = step * 100;
            k.update(0, 255, 1.0, 0, true, 0.0, t);
            assert_eq!(k.tick_cmd(1, t), None);
        }

        // Unknown throttle (accel = -1) with zero rumble -> still idle.
        k.update(0, 255, 1.0, -1, true, 0.0, 5_100);
        assert_eq!(k.tick_cmd(1, 5_100), None);

        // Rumble > 0.05 unlocks running for 300 ms when accel = -1.
        k.update(0, 255, 1.0, -1, true, 0.1, 5_200);
        assert_eq!(
            k.tick_cmd(1, 5_200),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 3
            })
        );
        // Drop rumble to 0.0: still running at +300 ms (5500), stops at +301 ms (5501).
        k.update(0, 255, 1.0, -1, true, 0.0, 5_400);
        k.update(0, 255, 1.0, -1, true, 0.0, 5_500);
        assert_eq!(k.tick_cmd(1, 5_500), None);
        k.update(0, 255, 1.0, -1, true, 0.0, 5_501);
        assert_eq!(k.tick_cmd(1, 5_501), Some(R2_HELD_IDLE_CMD));
    }

    #[test]
    fn drift_charge_tiers_and_half_rate_steer() {
        // Full steer (1.0): base = 3; tier 1 at 0.8 s -> 4; tiers 2 (2.0 s) & 3 (3.8 s) cap at 4.
        let mut k = KartTrigger::new();
        k.update(0, 255, 1.0, 1, true, 0.0, 0);
        assert_eq!(
            k.tick_cmd(1, 0),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 3
            })
        );
        k.update(0, 255, 1.0, 1, true, 0.0, 799);
        assert_eq!(k.tick_cmd(1, 799), None);
        k.update(0, 255, 1.0, 1, true, 0.0, 800);
        assert_eq!(
            k.tick_cmd(1, 800),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 4
            })
        );
        k.update(0, 255, 1.0, 1, true, 0.0, 2_000);
        assert_eq!(k.tick_cmd(1, 2_000), None);
        k.update(0, 255, 1.0, 1, true, 0.0, 3_800);
        assert_eq!(k.tick_cmd(1, 3_800), None);

        // Low steer (0.2 < 0.25 deadzone, < 0.35 engage): base = 1, charge rate = 0.5x.
        // Tiers arrive at 1.6 s (-> 2), 4.0 s (-> 3), 7.6 s (-> 4).
        let mut slow = KartTrigger::new();
        let mut t = 0u32;
        slow.update(0, 255, 0.2, 1, true, 0.0, t);
        assert_eq!(
            slow.tick_cmd(1, t),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 1
            })
        );

        let advance_to = |kt: &mut KartTrigger, cur: &mut u32, target: u32| {
            while *cur < target {
                let next = (*cur + 100).min(target);
                *cur = next;
                kt.update(0, 255, 0.2, 1, true, 0.0, next);
            }
        };

        advance_to(&mut slow, &mut t, 1_500);
        assert_eq!(slow.tick_cmd(1, t), None);
        t = 1_599;
        slow.update(0, 255, 0.2, 1, true, 0.0, t);
        assert_eq!(slow.tick_cmd(1, t), None);
        t = 1_600;
        slow.update(0, 255, 0.2, 1, true, 0.0, t);
        assert_eq!(
            slow.tick_cmd(1, t),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 2
            })
        );

        advance_to(&mut slow, &mut t, 3_999);
        assert_eq!(slow.tick_cmd(1, t), None);
        t = 4_000;
        slow.update(0, 255, 0.2, 1, true, 0.0, t);
        assert_eq!(
            slow.tick_cmd(1, t),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 3
            })
        );

        advance_to(&mut slow, &mut t, 7_599);
        assert_eq!(slow.tick_cmd(1, t), None);
        t = 7_600;
        slow.update(0, 255, 0.2, 1, true, 0.0, t);
        assert_eq!(
            slow.tick_cmd(1, t),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 4
            })
        );

        // Releasing R2 resets charge back to base 1.
        slow.update(0, 0, 0.2, 1, true, 0.0, 7_700);
        assert_eq!(slow.tick_cmd(1, 7_700), Some(R2_RELEASED_CMD));
        slow.update(0, 255, 0.2, 1, true, 0.0, 7_800);
        assert_eq!(
            slow.tick_cmd(1, 7_800),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 1
            })
        );
    }

    #[test]
    fn impact_triggers_once_locks_1200ms_and_steady_rumble_does_not_retrigger() {
        let mut k = KartTrigger::new();
        k.update(255, 255, 0.0, 1, true, 0.1, 0);
        assert_eq!(k.tick_cmd(0, 0), Some(L2_HELD_CMD));
        assert_eq!(
            k.tick_cmd(1, 0),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 1
            })
        );

        // Spike 0.1 -> 0.6 triggers 100 ms jolt on both held sides.
        k.update(255, 255, 0.0, 1, true, 0.6, 100);
        assert_eq!(k.tick_cmd(0, 100), Some(IMPACT_CMD));
        assert_eq!(k.tick_cmd(1, 100), Some(IMPACT_CMD));

        // Still active at 199 ms; restores prior commands at 200 ms.
        assert_eq!(k.tick_cmd(0, 199), None);
        assert_eq!(k.tick_cmd(1, 199), None);
        assert_eq!(k.tick_cmd(0, 200), Some(L2_HELD_CMD));
        assert_eq!(
            k.tick_cmd(1, 200),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 1
            })
        );

        // Holding steady 0.55 for 3 s never retriggers an impact jolt
        // (R2 may legitimately bump drift feedback tier while held with accel=1).
        for step in 1..=30 {
            let t = 200 + step * 100;
            k.update(255, 255, 0.0, 1, true, 0.55, t);
            assert_eq!(k.tick_cmd(0, t), None);
            assert_ne!(k.tick_cmd(1, t), Some(IMPACT_CMD));
        }

        // Verify explicit cooldown lock: drop low, then spike at +1199 ms (locked) vs +1200 ms.
        let mut k2 = KartTrigger::new();
        k2.update(0, 255, 0.0, 1, true, 0.1, 0);
        let _ = k2.tick_cmd(1, 0);
        k2.update(0, 255, 0.0, 1, true, 0.6, 100);
        assert_eq!(k2.tick_cmd(1, 100), Some(IMPACT_CMD));
        assert_eq!(
            k2.tick_cmd(1, 200),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 1
            })
        );
        for step in 1..=10 {
            let t = 200 + step * 100;
            k2.update(0, 255, 0.0, 1, true, 0.0, t);
            assert_ne!(k2.tick_cmd(1, t), Some(IMPACT_CMD));
        }
        // At t = 1299 ms (1199 ms since impact at 100) -> still locked.
        k2.update(0, 255, 0.0, 1, true, 0.6, 1_299);
        assert_eq!(k2.tick_cmd(1, 1_299), None);
        // Check fresh spike at t = 1300 (exactly 1200 ms after impact at 100) unlocks.
        let mut k3 = KartTrigger::new();
        k3.update(0, 255, 0.0, 1, true, 0.1, 0);
        let _ = k3.tick_cmd(1, 0);
        k3.update(0, 255, 0.0, 1, true, 0.6, 100);
        assert_eq!(k3.tick_cmd(1, 100), Some(IMPACT_CMD));
        assert_eq!(
            k3.tick_cmd(1, 200),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 1
            })
        );
        for step in 1..=10 {
            let t = 200 + step * 100;
            k3.update(0, 255, 0.0, 1, true, 0.0, t);
            assert_ne!(k3.tick_cmd(1, t), Some(IMPACT_CMD));
        }
        k3.update(0, 255, 0.0, 1, true, 0.6, 1_300);
        assert_eq!(k3.tick_cmd(1, 1_300), Some(IMPACT_CMD));
    }

    #[test]
    fn off_on_exit_race_and_watchdog_bypass_send_gap() {
        // in_race = false emits Off immediately even 5 ms after non-Off.
        let mut k = KartTrigger::new();
        k.update(0, 0, 0.0, 1, true, 0.0, 0);
        assert_eq!(k.tick_cmd(0, 0), Some(L2_RELEASED_CMD));
        assert_eq!(k.tick_cmd(1, 0), Some(R2_RELEASED_CMD));

        k.update(0, 0, 0.0, 1, false, 0.0, 5);
        assert_eq!(k.tick_cmd(0, 5), Some(KartCmd::Off));
        assert_eq!(k.tick_cmd(1, 5), Some(KartCmd::Off));
        // No repeat Off.
        assert_eq!(k.tick_cmd(0, 10), None);
        assert_eq!(k.tick_cmd(1, 10), None);

        // Watchdog: > 350 ms without update -> Off immediately.
        let mut w = KartTrigger::new();
        w.update(0, 0, 0.0, 1, true, 0.0, 100);
        assert_eq!(w.tick_cmd(0, 100), Some(L2_RELEASED_CMD));
        assert_eq!(w.tick_cmd(1, 100), Some(R2_RELEASED_CMD));
        assert_eq!(w.tick_cmd(0, 450), None);
        assert_eq!(w.tick_cmd(1, 450), None);
        assert_eq!(w.tick_cmd(0, 451), Some(KartCmd::Off));
        assert_eq!(w.tick_cmd(1, 451), Some(KartCmd::Off));
        assert_eq!(w.tick_cmd(0, 500), None);
        assert_eq!(w.tick_cmd(1, 500), None);
    }

    #[test]
    fn strength_25_percent_floors_at_one_and_keeps_off() {
        let mut k = KartTrigger::new();
        k.set_strength_percent(25);
        k.update(0, 0, 0.0, 1, true, 0.0, 0);
        // Weapon 4 * 0.25 = 1, Weapon 5 * 0.25 = 1.25 -> 1.
        assert_eq!(
            k.tick_cmd(0, 0),
            Some(KartCmd::Weapon {
                start: 3,
                end: 5,
                strength: 1
            })
        );
        assert_eq!(
            k.tick_cmd(1, 0),
            Some(KartCmd::Weapon {
                start: 3,
                end: 5,
                strength: 1
            })
        );
        // Feedback strength 1 * 0.25 = 0.25 -> floored at 1.
        k.update(255, 255, 0.0, 0, true, 0.0, 50);
        assert_eq!(
            k.tick_cmd(0, 50),
            Some(KartCmd::Feedback {
                start: 6,
                strength: 1
            })
        );
        assert_eq!(
            k.tick_cmd(1, 50),
            Some(KartCmd::Feedback {
                start: 6,
                strength: 1
            })
        );
        // Off stays Off.
        k.update(0, 0, 0.0, 0, false, 0.0, 60);
        assert_eq!(k.tick_cmd(0, 60), Some(KartCmd::Off));
        assert_eq!(k.tick_cmd(1, 60), Some(KartCmd::Off));
    }

    #[test]
    fn xbox_levels_are_multiples_of_655_and_unheld_l2_is_zero() {
        let mut k = KartTrigger::new();
        // Release + impact: neither held -> L2 and R2 stay 0.
        k.update(0, 0, 0.0, 1, true, 0.1, 0);
        assert_eq!(k.tick_xbox(0, 0), None);
        assert_eq!(k.tick_xbox(1, 0), None);
        k.update(0, 0, 0.0, 1, true, 0.6, 100);
        assert_eq!(k.tick_xbox(0, 100), None);
        assert_eq!(k.tick_xbox(1, 100), None);

        // Drift R2 at full steer (strength 3): 0.15 + 0.15 * 2/3 = 0.25 -> 25 * 655 = 16375.
        let mut k2 = KartTrigger::new();
        k2.update(0, 255, 1.0, 1, true, 0.1, 0);
        assert_eq!(k2.tick_xbox(0, 0), None);
        let r2 = k2.tick_xbox(1, 0).unwrap();
        assert_eq!(r2 % 655, 0);
        assert_eq!(r2, 25 * 655);

        // Impact while only R2 held: R2 = 0.45 -> 45 * 655; L2 stays 0.
        k2.update(0, 255, 1.0, 1, true, 0.6, 100);
        assert_eq!(k2.tick_xbox(0, 100), None);
        let r2_hit = k2.tick_xbox(1, 100).unwrap();
        assert_eq!(r2_hit % 655, 0);
        assert_eq!(r2_hit, 45 * 655);

        // Impact while L2 held: L2 = 0.30 -> 30 * 655.
        let mut k3 = KartTrigger::new();
        k3.update(255, 0, 0.0, 1, true, 0.1, 0);
        k3.update(255, 0, 0.0, 1, true, 0.6, 100);
        let l2_hit = k3.tick_xbox(0, 100).unwrap();
        assert_eq!(l2_hit % 655, 0);
        assert_eq!(l2_hit, 30 * 655);
        assert_eq!(k3.tick_xbox(1, 100), None);

        // After 100 ms, L2 returns to 0.
        assert_eq!(k3.tick_xbox(0, 200), Some(0));

        // 50 % strength stays multiple of 655.
        k3.set_strength_percent(50);
        k3.update(255, 0, 0.0, 1, true, 0.1, 1_400);
        k3.update(255, 0, 0.0, 1, true, 0.6, 1_500);
        let l2_half = k3.tick_xbox(0, 1_500).unwrap();
        assert_eq!(l2_half % 655, 0);
        assert_eq!(l2_half, 15 * 655);
    }

    #[test]
    fn min_send_gap_throttles_non_off_commands() {
        let mut k = KartTrigger::new();
        k.update(0, 0, 0.0, 1, true, 0.0, 0);
        assert_eq!(k.tick_cmd(1, 0), Some(R2_RELEASED_CMD));

        k.update(0, 255, 1.0, 1, true, 0.0, 20);
        assert_eq!(k.tick_cmd(1, 20), None); // 20 < 33 ms gap
        assert_eq!(k.tick_cmd(1, 32), None);
        assert_eq!(
            k.tick_cmd(1, 33),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 3
            })
        );
    }

    #[test]
    fn external_drift_tier_overrides_timer_and_resets_cleanly() {
        let run = |k: &mut KartTrigger,
                   t: &mut u32,
                   ms: u32,
                   r2: u8,
                   steer: f32,
                   accel: i8,
                   in_race: bool| {
            let mut cmds = Vec::new();
            let mut xboxes = Vec::new();
            for _ in 0..(ms / 5).max(1) {
                *t += 5;
                k.update(0, r2, steer, accel, in_race, 0.0, *t);
                if let Some(cmd) = k.tick_cmd(1, *t) {
                    cmds.push((*t, cmd));
                }
                if let Some(lv) = k.tick_xbox(1, *t) {
                    xboxes.push((*t, lv));
                }
            }
            (cmds, xboxes)
        };
        let last_cmd = |cmds: &[(u32, KartCmd)]| cmds.last().map(|&(_, c)| c);
        let jolts = |cmds: &[(u32, KartCmd)]| {
            cmds.iter()
                .enumerate()
                .filter_map(|(i, &(ts, c))| match c {
                    KartCmd::Vibration { amp, freq, .. } => {
                        let dur = cmds.get(i + 1).map(|&(next, _)| next - ts);
                        Some((amp, freq, dur))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };

        // 1. Default (-1 / never reported) still uses the internal timer.
        let mut timer_k = KartTrigger::new();
        let mut t = 0u32;
        let (cmds, _) = run(&mut timer_k, &mut t, 9_000, 255, 0.2, 1, true);
        assert_eq!(
            last_cmd(&cmds),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 4
            })
        );
        assert!(jolts(&cmds).is_empty());

        // 2. Reporting 0 disables the timer from the very first drift and holds light constant Feedback.
        let mut k = KartTrigger::new();
        let mut t = 0u32;
        k.set_drift_tier(0);
        run(&mut k, &mut t, 200, 0, 0.2, 1, true);
        let (cmds, _) = run(&mut k, &mut t, 9_000, 255, 0.2, 1, true);
        assert_eq!(last_cmd(&cmds), Some(R2_REPORTED_CMD));
        assert!(jolts(&cmds).is_empty());

        // 3. Tiers 1..=3 each emit one 40 Hz, 60 ms Vibration jolt (4 / 6 / 8) then return to R2_REPORTED_CMD.
        let mut all_cmds = Vec::new();
        let mut all_xbox = Vec::new();
        for tier in 1..=3 {
            k.set_drift_tier(tier);
            let (cmds, xboxes) = run(&mut k, &mut t, 500, 255, 1.0, 1, true);
            all_cmds.extend(cmds);
            all_xbox.extend(xboxes);
        }
        let j = jolts(&all_cmds);
        assert_eq!(j.len(), 3);
        for (idx, (amp, freq, dur)) in j.iter().enumerate() {
            assert_eq!(*amp, TIER_JOLT_AMP[idx]);
            assert_eq!(*freq, TIER_JOLT_HZ);
            // set_drift_tier stamps until = t0 + TIER_JOLT_MS; first 5 ms tick emits at t0 + 5, expires at t0 + 60.
            assert_eq!(*dur, Some(TIER_JOLT_MS - 5));
        }
        assert!(all_cmds
            .iter()
            .all(|&(_, c)| matches!(c, KartCmd::Vibration { .. }) || c == R2_REPORTED_CMD));
        assert_eq!(
            all_xbox.iter().map(|&(_, v)| v).collect::<Vec<_>>(),
            vec![20 * 655, 0, 32 * 655, 0, 45 * 655, 0]
        );

        // Re-reporting same/lower tier or 0 does not jolt again.
        k.set_drift_tier(3);
        let (cmds, _) = run(&mut k, &mut t, 300, 255, 1.0, 1, true);
        assert!(jolts(&cmds).is_empty());
        k.set_drift_tier(0);
        let (cmds, _) = run(&mut k, &mut t, 300, 255, 1.0, 1, true);
        assert!(jolts(&cmds).is_empty());

        // Jumping straight to tier 2 jolts once at amp 6.
        let mut jump = KartTrigger::new();
        let mut tj = 0u32;
        jump.set_drift_tier(0);
        run(&mut jump, &mut tj, 200, 0, 0.2, 1, true);
        run(&mut jump, &mut tj, 300, 255, 0.2, 1, true);
        jump.set_drift_tier(2);
        let (cmds, _) = run(&mut jump, &mut tj, 300, 255, 0.2, 1, true);
        assert_eq!(
            jolts(&cmds).iter().map(|x| x.0).collect::<Vec<_>>(),
            vec![6]
        );

        // 4. Values > 3 clamp to 3 (jolt amp 8).
        k.set_drift_tier(9);
        let (cmds, _) = run(&mut k, &mut t, 300, 255, 0.2, 1, true);
        assert_eq!(
            jolts(&cmds).iter().map(|x| x.0).collect::<Vec<_>>(),
            vec![8]
        );

        // 5. Releasing R2 mid-jolt stops jolt immediately and resets tier to 0 (staying game-reported).
        k.set_drift_tier(0);
        run(&mut k, &mut t, 200, 255, 0.2, 1, true);
        k.set_drift_tier(3);
        run(&mut k, &mut t, 20, 255, 0.2, 1, true);
        let (cmds, _) = run(&mut k, &mut t, 40, 0, 0.2, 1, true);
        assert!(!matches!(last_cmd(&cmds), Some(KartCmd::Vibration { .. })));
        let (cmds, _) = run(&mut k, &mut t, 6_000, 255, 0.2, 1, true);
        assert_eq!(last_cmd(&cmds), Some(R2_REPORTED_CMD));
        assert!(jolts(&cmds).is_empty());
        // Next drift tier 1 jolts again.
        k.set_drift_tier(1);
        let (cmds, _) = run(&mut k, &mut t, 300, 255, 0.2, 1, true);
        assert_eq!(
            jolts(&cmds).iter().map(|x| x.0).collect::<Vec<_>>(),
            vec![4]
        );

        // 6. Losing running state (accel=0) resets tier to 0 while staying in game-reported mode.
        k.set_drift_tier(2);
        run(&mut k, &mut t, 100, 255, 0.2, 1, true);
        run(&mut k, &mut t, 100, 255, 0.2, 0, true);
        let (cmds, _) = run(&mut k, &mut t, 6_000, 255, 0.2, 1, true);
        assert_eq!(last_cmd(&cmds), Some(R2_REPORTED_CMD));
        assert!(jolts(&cmds).is_empty());

        // 7. Leaving race (in_race=false) resets tier to 0 while staying in game-reported mode.
        k.set_drift_tier(3);
        run(&mut k, &mut t, 100, 255, 0.2, 1, true);
        run(&mut k, &mut t, 100, 255, 0.2, 1, false);
        let (cmds, _) = run(&mut k, &mut t, 6_000, 255, 0.2, 1, true);
        assert_eq!(last_cmd(&cmds), Some(R2_REPORTED_CMD));
        assert!(jolts(&cmds).is_empty());

        // 8. reset() clears jolt and resets tier to 0 while staying in game-reported mode.
        k.set_drift_tier(3);
        run(&mut k, &mut t, 100, 255, 0.2, 1, true);
        k.reset();
        assert_eq!(k.tick_cmd(1, t), Some(KartCmd::Off));
        let (cmds, _) = run(&mut k, &mut t, 6_000, 255, 0.2, 1, true);
        assert_eq!(last_cmd(&cmds), Some(R2_REPORTED_CMD));
        assert!(jolts(&cmds).is_empty());

        // 9. Reporting a level while not drifting treats it as 0 (no later jolt, disables timer).
        let mut idle = KartTrigger::new();
        let mut ti = 0u32;
        run(&mut idle, &mut ti, 100, 0, 0.2, 1, true);
        idle.set_drift_tier(2);
        let (cmds, _) = run(&mut idle, &mut ti, 6_000, 255, 0.2, 1, true);
        assert_eq!(last_cmd(&cmds), Some(R2_REPORTED_CMD));
        assert!(jolts(&cmds).is_empty());

        // 10. Negative value (< 0) restores timer mode.
        k.set_drift_tier(-5);
        run(&mut k, &mut t, 100, 0, 0.2, 1, true);
        let (cmds, _) = run(&mut k, &mut t, 9_000, 255, 0.2, 1, true);
        assert_eq!(
            last_cmd(&cmds),
            Some(KartCmd::Feedback {
                start: 4,
                strength: 4
            })
        );
    }

    #[test]
    fn game_reported_impacts_disable_guessing_and_cooldown() {
        let step = |k: &mut KartTrigger,
                    t: &mut u32,
                    ms: u32,
                    l2: u8,
                    r2: u8,
                    rumble: f32,
                    in_race: bool| {
            let mut out = [Vec::new(), Vec::new()];
            for _ in 0..(ms / 5).max(1) {
                *t += 5;
                k.update(l2, r2, 0.5, 1, in_race, rumble, *t);
                for side in 0..2 {
                    if let Some(cmd) = k.tick_cmd(side, *t) {
                        out[side as usize].push((*t, cmd));
                    }
                }
            }
            out
        };
        let impacts = |cmds: &[(u32, KartCmd)]| {
            cmds.iter()
                .filter(|&&(_, c)| matches!(c, KartCmd::Vibration { .. }))
                .map(|&(_, c)| c)
                .collect::<Vec<_>>()
        };

        // Default (no set_impact call) still guesses from rumble spikes.
        let mut def = KartTrigger::new();
        let mut td = 0u32;
        step(&mut def, &mut td, 200, 255, 255, 0.02, true);
        let out = step(&mut def, &mut td, 200, 255, 255, 0.8, true);
        assert_eq!(impacts(&out[0]), vec![IMPACT_CMD]);
        assert_eq!(impacts(&out[1]), vec![IMPACT_CMD]);

        // set_impact(0) disables rumble-spike guessing.
        let mut k = KartTrigger::new();
        let mut t = 0u32;
        k.set_drift_tier(0);
        k.set_impact(0);
        step(&mut k, &mut t, 200, 255, 255, 0.02, true);
        let out = step(&mut k, &mut t, 300, 255, 255, 0.8, true);
        assert!(impacts(&out[0]).is_empty());
        assert!(impacts(&out[1]).is_empty());

        // set_impact(1) jolts every currently held trigger.
        k.set_impact(1);
        let out = step(&mut k, &mut t, 200, 255, 255, 0.0, true);
        assert_eq!(impacts(&out[0]), vec![IMPACT_CMD]);
        assert_eq!(impacts(&out[1]), vec![IMPACT_CMD]);

        // Only held triggers jolt.
        step(&mut k, &mut t, 300, 0, 255, 0.0, true);
        k.set_impact(1);
        let out = step(&mut k, &mut t, 200, 0, 255, 0.0, true);
        assert!(impacts(&out[0]).is_empty());
        assert_eq!(impacts(&out[1]), vec![IMPACT_CMD]);

        // Cooldown is HOST_IMPACT_COOLDOWN_MS (300 ms).
        step(&mut k, &mut t, 400, 0, 255, 0.0, true);
        let mut burst = Vec::new();
        for _ in 0..10 {
            k.set_impact(1);
            let out = step(&mut k, &mut t, 20, 0, 255, 0.0, true);
            burst.extend(out[1].iter().copied());
        }
        assert_eq!(impacts(&burst).len(), 1);

        // Collision takes priority over a simultaneous drift tier jolt.
        let mut prio = KartTrigger::new();
        let mut tp = 0u32;
        prio.set_drift_tier(0);
        prio.set_impact(0);
        step(&mut prio, &mut tp, 300, 0, 255, 0.0, true);
        prio.set_impact(1);
        prio.set_drift_tier(1);
        let out = step(&mut prio, &mut tp, 300, 0, 255, 0.0, true);
        assert_eq!(impacts(&out[1]), vec![IMPACT_CMD]);

        // Ignored outside race; negative value restores rumble guessing.
        step(&mut k, &mut t, 100, 0, 0, 0.0, false);
        k.set_impact(1);
        let out = step(&mut k, &mut t, 100, 0, 0, 0.0, false);
        assert!(impacts(&out[1]).is_empty());

        k.set_impact(-1);
        step(&mut k, &mut t, 300, 255, 255, 0.02, true);
        let out = step(&mut k, &mut t, 200, 255, 255, 0.8, true);
        assert_eq!(impacts(&out[1]), vec![IMPACT_CMD]);
    }
}
