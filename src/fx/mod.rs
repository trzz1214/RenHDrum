//! Synthesized effects core: produces a `RenHdSideSample` every 5 ms and mixes it with the game's HD Rumble.
//!
//! Passes A+B: core, grip / trigger routing, state flags, cooldowns, gate/settle, grab. No allocation in `mix`.

pub mod kinds;
pub mod replay;
pub mod tuning;

use crate::device::{FAMILY_FLYDIGI, FAMILY_XBOX};
use crate::ffi::RenHdSideSample;
use kinds::*;
use tuning::Tuning;

pub const MAX_VOICES: usize = 12;
const DEFAULT_LOW_HZ: f32 = 160.0;
const DEFAULT_HIGH_HZ: f32 = 320.0;
const REPEAT_WINDOW_MS: u32 = 2000;
const REPEAT_STEP: f32 = 0.08;
const REPEAT_FLOOR: f32 = 0.65;
const MIN_SIDE: f32 = 0.15;
const LOOP_IN_MS: f32 = 60.0;
const LOOP_OUT_MS: f32 = 250.0;
const DUCK_MS: f32 = 20.0;
const SUSPEND_FADE_MS: u32 = 30;
const PULSE_GAP_MS: u32 = 80;
const PULSE_Q: usize = 4;
const GRAB_MAX_MS: u32 = 1500;
const TABLE_KEYS: usize = 64;
const TUNING_CHECK_MS: u32 = 1000;
const FATIGUE_ACTIVE_MS: f32 = 15_000.0;
const FATIGUE_RESET_SILENT_MS: f32 = 1_000.0;
const FATIGUE_MIN_SCALE: f32 = 0.50;
const FATIGUE_RAMP_DOWN_MS: f32 = 1_000.0;
const FATIGUE_RECOVER_MS: f32 = 2_000.0;
const TONE_ATTACK_MS: f32 = 18.0;
const TONE_RELEASE_MS: f32 = 50.0;
const TONE_MAX_HOLD_MS: u32 = 1800;

pub const STATE_SUSPEND: u32 = 1;
pub const STATE_HANDS_BUSY: u32 = 2;
pub const STATE_UNDERWATER: u32 = 4;
pub const STATE_HARD_MUTE: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxErr {
    /// Kind outside the table.
    Invalid,
    /// Swallowed by cooldown / suspend / hands-busy.
    Dropped,
}

/// Built-in cooldown per kind (ms).
fn kind_cooldown(kind: usize) -> u32 {
    match kind as u32 {
        FX_HEAL => 600,
        FX_PICKUP => 60,
        FX_DRY => 200,
        _ => 0,
    }
}

/// Impact group: also produces a trigger kick.
fn is_impact(kind: u32) -> bool {
    matches!(
        kind,
        FX_THUD
            | FX_HIT_TAKEN
            | FX_HIT_DEALT
            | FX_SLAM
            | FX_LAND
            | FX_LAND_SOFT
            | FX_CRACK
            | FX_SNAP
    )
}

#[derive(Clone, Copy, Default)]
struct PulseQ {
    q: [(u32, f32); PULSE_Q],
    len: usize,
    last_sched: Option<u32>,
}

#[derive(Clone, Copy)]
struct SettleSlot {
    key: u32,
    stable: i32,
    cand: i32,
    since: u32,
}

#[derive(Clone, Copy, Default)]
struct Voice {
    active: bool,
    curated: bool,
    moment: bool,
    id: u32,
    kind: usize,
    start: u32,
    strength: f32,
    pan: f32,
    /// Tuning `ms_scale` frozen at play time.
    ms: f32,
}

#[derive(Clone, Copy, Default)]
struct LoopState {
    target: f32,
    cur: f32,
    pan: f32,
    curated: bool,
}

#[derive(Clone, Copy, Default)]
struct ToneState {
    active: bool,
    timed_out: bool,
    started_at: u32,
    target_lo_amp: f32,
    lo_hz: f32,
    target_hi_amp: f32,
    hi_hz: f32,
    pan: f32,
    env: f32,
}

#[derive(Clone, Copy, Default)]
struct Band {
    sum: f32,
    best: f32,
    f: f32,
}
impl Band {
    fn add(&mut self, a: f32, f: f32) {
        if a > 0.0 {
            self.sum += a;
            if a > self.best {
                self.best = a;
                self.f = f;
            }
        }
    }
}

/// Side factors (left, right) from pan -1..+1; the far side keeps 15%.
fn side_gains(pan: f32) -> (f32, f32) {
    let p = pan.clamp(-1.0, 1.0);
    (
        1.0 - p.max(0.0) * (1.0 - MIN_SIDE),
        1.0 + p.min(0.0) * (1.0 - MIN_SIDE),
    )
}

pub struct Fx {
    voices: [Voice; MAX_VOICES],
    loops: [LoopState; LOOP_COUNT],
    rep: [Option<(u32, f32)>; FX_KIND_COUNT],
    next_id: u32,
    last_mix: Option<u32>,
    duck: f32,
    family: i32,
    flags: u32,
    suspend_at: Option<u32>,
    hard_mute_at: Option<u32>,
    last_play: [Option<u32>; FX_KIND_COUNT],
    pulses: [PulseQ; 2],
    grab: Option<(u32, f32)>,
    grab_locked: bool,
    gates: [Option<(u32, u32)>; TABLE_KEYS],
    settles: [Option<SettleSlot>; TABLE_KEYS],
    tuning: Tuning,
    tuning_dir: Option<std::path::PathBuf>,
    tuning_check: Option<u32>,
    tuning_mtime: Option<std::time::SystemTime>,
    tuning_err: bool,
    tone: ToneState,
    fatigue_active_ms: f32,
    fatigue_silent_ms: f32,
    fatigue_scale: f32,
}

impl Default for Fx {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Fx {
    /// `family`: `device::FAMILY_*` (Xbox and Flydigi drop the high band of fx except for moment one-shots).
    pub fn new(family: i32) -> Self {
        Self {
            voices: [Voice::default(); MAX_VOICES],
            loops: [LoopState::default(); LOOP_COUNT],
            rep: [None; FX_KIND_COUNT],
            next_id: 0,
            last_mix: None,
            duck: 1.0,
            // Same rotary motors, same rules.
            family: if family == FAMILY_FLYDIGI {
                FAMILY_XBOX
            } else {
                family
            },
            flags: 0,
            suspend_at: None,
            hard_mute_at: None,
            last_play: [None; FX_KIND_COUNT],
            pulses: [PulseQ::default(); 2],
            grab: None,
            grab_locked: false,
            gates: [None; TABLE_KEYS],
            settles: [None; TABLE_KEYS],
            tuning: Tuning::default(),
            tuning_dir: None,
            tuning_check: None,
            tuning_mtime: None,
            tuning_err: false,
            tone: ToneState::default(),
            fatigue_active_ms: 0.0,
            fatigue_silent_ms: 0.0,
            fatigue_scale: 1.0,
        }
    }

    /// Folder of `renhdrum_fx_tuning.json` (default: next to the DLL, like the trace flag). Forces a re-check.
    pub fn set_tuning_dir(&mut self, dir: Option<std::path::PathBuf>) {
        self.tuning_dir = dir;
        self.tuning_check = None;
        self.tuning_mtime = None;
        self.tuning = Tuning::default();
    }

    /// True once per broken tuning file (the old values stay); the host wrapper logs it.
    pub fn take_tuning_error(&mut self) -> bool {
        std::mem::take(&mut self.tuning_err)
    }

    /// At most once a second, outside `mix`: reload the tuning file when its mtime changed.
    /// No file = factory table. Broken file = keep the current values, flag one error.
    fn refresh_tuning(&mut self, now_ms: u32) {
        if matches!(self.tuning_check, Some(c) if now_ms.wrapping_sub(c) < TUNING_CHECK_MS) {
            return;
        }
        self.tuning_check = Some(now_ms);
        let path = crate::settings::HdRumbleSettings::flag_path(
            tuning::TUNING_FILE,
            self.tuning_dir.as_deref(),
        );
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if mtime == self.tuning_mtime {
            return;
        }
        self.tuning_mtime = mtime;
        if mtime.is_none() {
            self.tuning = Tuning::default();
            return;
        }
        match std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| tuning::parse(&t))
        {
            Some(t) => self.tuning = t,
            None => self.tuning_err = true,
        }
    }

    /// Host state flags (STATE_*).
    /// SUSPEND on: voices + non-curated layers fade out in 30 ms, trigger / grab pulses clear at once.
    /// HARD_MUTE on: all voices + layers (curated included) + tone channel + trigger / grab pulses stop at once.
    pub fn state(&mut self, flags: u32, now_ms: u32) {
        self.refresh_tuning(now_ms);
        if flags & STATE_SUSPEND != 0 && self.flags & STATE_SUSPEND == 0 {
            self.suspend_at = Some(now_ms);
            for l in self.loops.iter_mut() {
                if !l.curated {
                    l.target = 0.0;
                }
            }
            self.pulses = [PulseQ::default(); 2];
            self.grab = None;
            self.grab_locked = false;
        }
        if flags & STATE_HARD_MUTE != 0 && self.flags & STATE_HARD_MUTE == 0 {
            self.hard_mute_at = Some(now_ms);
            for l in self.loops.iter_mut() {
                l.target = 0.0;
            }
            self.tone.active = false;
            self.tone.timed_out = false;
            self.pulses = [PulseQ::default(); 2];
            self.grab = None;
            self.grab_locked = false;
        }
        self.flags = flags;
    }

    fn suspended(&self) -> bool {
        self.flags & STATE_SUSPEND != 0
    }

    fn hard_muted(&self) -> bool {
        self.flags & STATE_HARD_MUTE != 0
    }

    /// New trigger kick for `side` (0 = L2, 1 = R2), if due.
    pub fn take_trigger_pulse(&mut self, side: usize, now_ms: u32) -> Option<f32> {
        let p = self.pulses.get_mut(side)?;
        if p.len == 0 || now_ms.wrapping_sub(p.q[0].0) > u32::MAX / 2 {
            return None;
        }
        let lvl = p.q[0].1;
        p.q.copy_within(1..p.len, 0);
        p.len -= 1;
        Some(lvl)
    }

    fn enqueue_pulse(&mut self, side: usize, level: f32, now_ms: u32) {
        let p = &mut self.pulses[side];
        if level < 0.05 || p.len == PULSE_Q {
            return;
        }
        let due = match p.last_sched {
            Some(l) if now_ms.wrapping_sub(l) < PULSE_GAP_MS => l.wrapping_add(PULSE_GAP_MS),
            _ => now_ms,
        };
        p.last_sched = Some(due);
        p.q[p.len] = (due, level.min(1.0));
        p.len += 1;
    }

    /// Hold the trigger while grabbed. on=true starts (no extension if already held), false releases at once.
    /// 1500 ms watchdog: after expiry, on=false is needed before starting again. Returns false if swallowed.
    pub fn grab(&mut self, on: bool, level: f32, now_ms: u32) -> bool {
        if !on {
            self.grab = None;
            self.grab_locked = false;
            return true;
        }
        if self.suspended() || self.hard_muted() {
            return false;
        }
        self.expire_grab(now_ms);
        match &mut self.grab {
            Some(g) => g.1 = level.clamp(0.0, 1.0),
            None if !self.grab_locked => self.grab = Some((now_ms, level.clamp(0.0, 1.0))),
            None => {}
        }
        true
    }

    fn expire_grab(&mut self, now_ms: u32) {
        if let Some((start, _)) = self.grab {
            if now_ms.wrapping_sub(start) >= GRAB_MAX_MS {
                self.grab = None;
                self.grab_locked = true;
            }
        }
    }

    /// Trigger hold level (both triggers) if still held.
    pub fn take_trigger_hold(&mut self, now_ms: u32) -> Option<f32> {
        self.expire_grab(now_ms);
        self.grab.map(|g| g.1)
    }

    /// 1 = allowed (and starts the cooldown), 0 = still cooling down. Beyond 64 keys: allowed.
    pub fn gate(&mut self, key: u32, cooldown_ms: u32, now_ms: u32) -> bool {
        let slot = self
            .gates
            .iter()
            .position(|g| matches!(g, Some((k, _)) if *k == key));
        match slot {
            Some(i) => {
                let last = self.gates[i].unwrap().1;
                if now_ms.wrapping_sub(last) < cooldown_ms {
                    return false;
                }
                self.gates[i] = Some((key, now_ms));
            }
            None => {
                if let Some(i) = self.gates.iter().position(|g| g.is_none()) {
                    self.gates[i] = Some((key, now_ms));
                }
            }
        }
        true
    }

    /// Stable value: `value` must stay unchanged for `hold_ms` to be accepted (the first call for a key is accepted at once).
    /// Beyond 64 keys: returns `value`.
    pub fn settle(&mut self, key: u32, value: i32, hold_ms: u32, now_ms: u32) -> i32 {
        let i = match self
            .settles
            .iter()
            .position(|s| matches!(s, Some(s) if s.key == key))
        {
            Some(i) => i,
            None => match self.settles.iter().position(|s| s.is_none()) {
                Some(i) => {
                    self.settles[i] = Some(SettleSlot {
                        key,
                        stable: value,
                        cand: value,
                        since: now_ms,
                    });
                    return value;
                }
                None => return value,
            },
        };
        let s = self.settles[i].as_mut().unwrap();
        if value != s.cand {
            s.cand = value;
            s.since = now_ms;
        }
        if s.cand != s.stable && now_ms.wrapping_sub(s.since) >= hold_ms {
            s.stable = s.cand;
        }
        s.stable
    }

    /// One shot. `front` -1 (behind)..+1 (in front): behind is heavy in the grips,
    /// in front (>0.2, impact group) adds one kick on the trigger.
    pub fn play(
        &mut self,
        kind: u32,
        strength: f32,
        pan: f32,
        front: f32,
        now_ms: u32,
    ) -> Result<u32, FxErr> {
        self.play_inner(kind, strength, pan, front, now_ms, false)
    }

    /// Curated accent: passes `STATE_SUSPEND`, stops only on `STATE_HARD_MUTE`,
    /// and never produces a trigger pulse (`front = 0`).
    pub fn play_curated(
        &mut self,
        kind: u32,
        strength: f32,
        pan: f32,
        now_ms: u32,
    ) -> Result<u32, FxErr> {
        self.play_inner(kind, strength, pan, 0.0, now_ms, true)
    }

    fn play_inner(
        &mut self,
        kind: u32,
        strength: f32,
        pan: f32,
        front: f32,
        now_ms: u32,
        curated: bool,
    ) -> Result<u32, FxErr> {
        let flagged_moment = kind & FX_MOMENT != 0;
        let base_kind = kind & !FX_MOMENT;
        let ki = base_kind as usize;
        if ki >= FX_KIND_COUNT {
            return Err(FxErr::Invalid);
        }
        let moment = flagged_moment || base_kind >= FX_MOMENT_CHARGE;
        self.refresh_tuning(now_ms);
        let (gain, ms) = (self.tuning.kind_gain[ki], self.tuning.kind_ms[ki]);
        if gain <= 0.0 {
            return Err(FxErr::Dropped);
        }
        if self.hard_muted()
            || (!curated && self.suspended())
            || (!curated && base_kind == FX_SWEEP && self.flags & STATE_HANDS_BUSY != 0)
            || matches!(self.last_play[ki], Some(l) if now_ms.wrapping_sub(l) < kind_cooldown(ki))
        {
            return Err(FxErr::Dropped);
        }
        self.last_play[ki] = Some(now_ms);
        let front = if curated { 0.0 } else { front.clamp(-1.0, 1.0) };
        let mut s = strength.clamp(0.0, 1.0);
        if !KINDS[ki].no_repeat_decay {
            let f = match self.rep[ki] {
                Some((last, f)) if now_ms.wrapping_sub(last) < REPEAT_WINDOW_MS => {
                    (f - REPEAT_STEP).max(REPEAT_FLOOR)
                }
                _ => 1.0,
            };
            self.rep[ki] = Some((now_ms, f));
            s *= f;
        }
        s *= gain;
        if !curated && front > 0.2 && is_impact(base_kind) {
            let g = side_gains(pan);
            self.enqueue_pulse(0, (s * front * g.0).min(1.0), now_ms);
            self.enqueue_pulse(1, (s * front * g.1).min(1.0), now_ms);
        }
        if !moment {
            s *= 0.5 + 0.5 * (-front).max(0.0);
        }
        let slot = self
            .voices
            .iter()
            .position(|v| !v.active)
            .unwrap_or_else(|| {
                // over 12: drop the oldest voice (smallest id)
                (0..MAX_VOICES).min_by_key(|&i| self.voices[i].id).unwrap()
            });
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.voices[slot] = Voice {
            active: true,
            curated,
            moment,
            id,
            kind: ki,
            start: now_ms,
            strength: s,
            pan,
            ms,
        };
        Ok(id)
    }

    /// Continuous layer: level 0 = fade out. Never produces a trigger kick.
    pub fn loop_set(
        &mut self,
        loop_kind: u32,
        level: f32,
        pan: f32,
        now_ms: u32,
    ) -> Result<(), FxErr> {
        self.loop_set_inner(loop_kind, level, pan, now_ms, false)
    }

    /// Curated continuous layer (e.g. a weather transition): passes `STATE_SUSPEND`, stops only on `STATE_HARD_MUTE`.
    pub fn loop_set_curated(
        &mut self,
        loop_kind: u32,
        level: f32,
        pan: f32,
        now_ms: u32,
    ) -> Result<(), FxErr> {
        self.loop_set_inner(loop_kind, level, pan, now_ms, true)
    }

    fn loop_set_inner(
        &mut self,
        loop_kind: u32,
        level: f32,
        pan: f32,
        now_ms: u32,
        curated: bool,
    ) -> Result<(), FxErr> {
        self.refresh_tuning(now_ms);
        let blocked = self.hard_muted() || (!curated && self.suspended());
        let l = self
            .loops
            .get_mut(loop_kind as usize)
            .ok_or(FxErr::Invalid)?;
        if blocked {
            return Err(FxErr::Dropped);
        }
        l.target = level.clamp(0.0, 1.0);
        l.pan = pan;
        l.curated = curated;
        Ok(())
    }

    /// Clean tone channel (5-note melody): attack ~18 ms, sustain, release ~50 ms, auto-cut after 1.8 s of stuck hold.
    /// Silent on `FAMILY_XBOX` and under `STATE_HARD_MUTE`; never produces a trigger pulse.
    pub fn tone(
        &mut self,
        lo_amp: f32,
        lo_hz: f32,
        hi_amp: f32,
        hi_hz: f32,
        pan: f32,
        now_ms: u32,
    ) {
        let la = if lo_amp.is_finite() {
            lo_amp.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let ha = if hi_amp.is_finite() {
            hi_amp.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lf = if lo_hz.is_finite() && lo_hz > 0.0 {
            lo_hz
        } else {
            DEFAULT_LOW_HZ
        };
        let hf = if hi_hz.is_finite() && hi_hz > 0.0 {
            hi_hz
        } else {
            DEFAULT_HIGH_HZ
        };
        let p = if pan.is_finite() {
            pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if self.hard_muted() || (la <= 0.0 && ha <= 0.0) {
            self.tone.active = false;
            self.tone.timed_out = false;
            return;
        }
        let changed = !self.tone.active
            || (lf - self.tone.lo_hz).abs() > 0.5
            || (hf - self.tone.hi_hz).abs() > 0.5
            || (p - self.tone.pan).abs() > 0.05;
        if changed {
            self.tone.started_at = now_ms;
            self.tone.timed_out = false;
        }
        self.tone.active = true;
        self.tone.target_lo_amp = la;
        self.tone.lo_hz = lf;
        self.tone.target_hi_amp = ha;
        self.tone.hi_hz = hf;
        self.tone.pan = p;
    }

    /// Mix fx with the game sample (None = silent). Call every 5 ms.
    pub fn mix(
        &mut self,
        now_ms: u32,
        game_l: Option<RenHdSideSample>,
        game_r: Option<RenHdSideSample>,
    ) -> (RenHdSideSample, RenHdSideSample) {
        let dt = self
            .last_mix
            .map_or(0.0, |l| now_ms.wrapping_sub(l).min(1000) as f32);
        self.last_mix = Some(now_ms);
        let mut lo = [Band::default(); 2];
        let mut hi = [Band::default(); 2];
        let mut suspend_fade = 1.0f32;
        if let Some(at) = self.suspend_at {
            if self.suspended() {
                let el = now_ms.wrapping_sub(at);
                if el >= SUSPEND_FADE_MS {
                    for v in self.voices.iter_mut() {
                        if !v.curated {
                            *v = Voice::default();
                        }
                    }
                    for l in self.loops.iter_mut() {
                        if !l.curated {
                            *l = LoopState::default();
                        }
                    }
                    self.suspend_at = None;
                    suspend_fade = 0.0;
                } else {
                    suspend_fade = 1.0 - el as f32 / SUSPEND_FADE_MS as f32;
                }
            } else {
                self.suspend_at = None;
            }
        }
        let mut hard_fade = 1.0f32;
        if let Some(at) = self.hard_mute_at {
            if self.hard_muted() {
                let el = now_ms.wrapping_sub(at);
                if el >= SUSPEND_FADE_MS {
                    self.voices = [Voice::default(); MAX_VOICES];
                    self.loops = [LoopState::default(); LOOP_COUNT];
                    self.tone.active = false;
                    self.tone.env = 0.0;
                    self.hard_mute_at = None;
                    hard_fade = 0.0;
                } else {
                    hard_fade = 1.0 - el as f32 / SUSPEND_FADE_MS as f32;
                }
            } else {
                self.hard_mute_at = None;
            }
        }

        // Find the highest active priority tier to duck T2 <= 0.25 and cut T1 = 0.0.
        let mut has_t3 = false;
        let mut has_t2 = false;
        let mut any = false;
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let t = now_ms.wrapping_sub(v.start);
            let dur = kind_duration_ms(v.kind) as f32 * v.ms;
            if t as f32 >= dur {
                v.active = false;
                continue;
            }
            let vfade = if v.curated {
                hard_fade
            } else {
                suspend_fade.min(hard_fade)
            };
            if vfade <= 0.0 {
                continue;
            }
            any = true;
            match KINDS[v.kind].tier {
                Tier::T3 => has_t3 = true,
                Tier::T2 => has_t2 = true,
                Tier::T1 => {}
            }
        }
        let tier_scale = |tier: Tier| match tier {
            Tier::T3 => 1.0,
            Tier::T2 => {
                if has_t3 {
                    0.25
                } else {
                    1.0
                }
            }
            Tier::T1 => {
                if has_t3 || has_t2 {
                    0.0
                } else {
                    1.0
                }
            }
        };

        let drop_hi = self.family == FAMILY_XBOX;
        for v in self.voices.iter().filter(|v| v.active) {
            let vfade = if v.curated {
                hard_fade
            } else {
                suspend_fade.min(hard_fade)
            };
            let ts = tier_scale(KINDS[v.kind].tier);
            if vfade <= 0.0 || ts <= 0.0 {
                continue;
            }
            let t = now_ms.wrapping_sub(v.start);
            let dur = kind_duration_ms(v.kind) as f32 * v.ms;
            let kd = &KINDS[v.kind];
            let pan = if kd.sweep {
                let x = (t as f32 / dur) * 2.0 - 1.0;
                if v.pan >= 0.0 {
                    x
                } else {
                    -x
                }
            } else {
                v.pan
            };
            let g = side_gains(pan);
            let (la, lf, ha, hf) = eval(v.kind, t as f32 / v.ms);
            let keep_hi = !drop_hi || v.moment;
            for (i, gain) in [g.0, g.1].into_iter().enumerate() {
                lo[i].add(la * v.strength * gain * vfade * ts, lf);
                if keep_hi {
                    hi[i].add(ha * v.strength * gain * vfade * ts, hf);
                }
            }
        }
        let duck_to = if any { 0.5 } else { 1.0 };
        let step = if dt > 0.0 { dt / DUCK_MS } else { 0.0 };
        self.duck += (duck_to - self.duck).clamp(-step, step);
        for (kind, l) in self.loops.iter_mut().enumerate() {
            let ms = self.tuning.loop_ms[kind];
            let rate = if l.target > l.cur {
                dt / (LOOP_IN_MS * ms)
            } else {
                dt / (LOOP_OUT_MS * ms)
            };
            l.cur += (l.target - l.cur).clamp(-rate, rate);
            let lfade = if l.curated {
                hard_fade
            } else {
                suspend_fade.min(hard_fade)
            };
            let ts = tier_scale(loop_tier(kind));
            if l.cur <= 0.0 || lfade <= 0.0 || ts <= 0.0 {
                continue;
            }
            let (la, lf, ha, hf) = loop_wave(kind, l.cur, now_ms);
            let g = side_gains(l.pan);
            let lg = self.tuning.loop_gain[kind];
            for (i, gain) in [g.0, g.1].into_iter().enumerate() {
                lo[i].add(la * gain * lg * self.duck * lfade * ts, lf);
                if !drop_hi {
                    hi[i].add(ha * gain * lg * self.duck * lfade * ts, hf);
                }
            }
        }

        // Clean tone channel: auto-cut if stuck > 1.8 s, silent on Xbox.
        if self.tone.active
            && !self.tone.timed_out
            && now_ms.wrapping_sub(self.tone.started_at) >= TONE_MAX_HOLD_MS
        {
            self.tone.timed_out = true;
        }
        let tone_want = if self.tone.active && !self.tone.timed_out && !self.hard_muted() {
            1.0
        } else {
            0.0
        };
        if tone_want > self.tone.env {
            let step = if dt > 0.0 {
                dt / TONE_ATTACK_MS
            } else {
                5.0 / TONE_ATTACK_MS
            };
            self.tone.env = (self.tone.env + step).min(tone_want);
        } else if tone_want < self.tone.env {
            let step = if dt > 0.0 { dt / TONE_RELEASE_MS } else { 1.0 };
            self.tone.env = (self.tone.env - step).max(tone_want);
        }
        if self.tone.env > 0.0 && self.family != FAMILY_XBOX {
            let g = side_gains(self.tone.pan);
            let e = self.tone.env * hard_fade;
            for (i, gain) in [g.0, g.1].into_iter().enumerate() {
                lo[i].add(self.tone.target_lo_amp * e * gain, self.tone.lo_hz);
                hi[i].add(self.tone.target_hi_amp * e * gain, self.tone.hi_hz);
            }
        }

        for i in 0..2 {
            if self.flags & STATE_UNDERWATER != 0 {
                lo[i].sum *= 1.2;
                hi[i].sum *= 0.3;
            }
        }

        // Light fatigue limiter: synthesized FX running > 15 s without a pause >= 1 s
        // are compressed to 50%, recovering while quiet (the game's own rumble is untouched).
        let fx_nonzero = lo.iter().any(|b| b.sum > 1e-4) || hi.iter().any(|b| b.sum > 1e-4);
        if fx_nonzero {
            self.fatigue_silent_ms = 0.0;
            self.fatigue_active_ms =
                (self.fatigue_active_ms + dt).min(FATIGUE_ACTIVE_MS + FATIGUE_RAMP_DOWN_MS);
            if self.fatigue_active_ms > FATIGUE_ACTIVE_MS && dt > 0.0 {
                let drop = (dt / FATIGUE_RAMP_DOWN_MS) * (1.0 - FATIGUE_MIN_SCALE);
                self.fatigue_scale = (self.fatigue_scale - drop).max(FATIGUE_MIN_SCALE);
            }
        } else {
            self.fatigue_silent_ms += dt;
            if self.fatigue_silent_ms >= FATIGUE_RESET_SILENT_MS {
                self.fatigue_active_ms = 0.0;
                if dt > 0.0 {
                    let rec = (dt / FATIGUE_RECOVER_MS) * (1.0 - FATIGUE_MIN_SCALE);
                    self.fatigue_scale = (self.fatigue_scale + rec).min(1.0);
                }
            }
        }
        for i in 0..2 {
            lo[i].sum *= self.fatigue_scale;
            hi[i].sum *= self.fatigue_scale;
        }

        let side = |i: usize, game: Option<RenHdSideSample>| {
            let g = game.unwrap_or(RenHdSideSample {
                amp_low: 0.0,
                freq_low: DEFAULT_LOW_HZ,
                amp_high: 0.0,
                freq_high: DEFAULT_HIGH_HZ,
            });
            let (al, fl) = blend(g.amp_low, g.freq_low, lo[i]);
            let (ah, fh) = blend(g.amp_high, g.freq_high, hi[i]);
            RenHdSideSample {
                amp_low: al,
                freq_low: fl,
                amp_high: ah,
                freq_high: fh,
            }
        };
        (side(0, game_l), side(1, game_r))
    }

    #[cfg(test)]
    fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }
}

/// Soft limit: game + fx * (1 - 0.5 * game), capped at 1; frequency follows the louder source.
fn blend(game_a: f32, game_f: f32, fx: Band) -> (f32, f32) {
    let g = if game_a.is_finite() {
        game_a.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let gf = if game_f.is_finite() {
        game_f.max(0.0)
    } else {
        0.0
    };
    let fa = fx.sum.min(1.0);
    let a = (g + fa * (1.0 - 0.5 * g)).min(1.0);
    (a, if fa > g { fx.f } else { gf })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(fx: &mut Fx, from: u32, to: u32) -> Vec<(RenHdSideSample, RenHdSideSample)> {
        (from..=to)
            .step_by(5)
            .map(|t| fx.mix(t, None, None))
            .collect()
    }

    #[test]
    fn every_kind_sounds_then_silences() {
        for k in 0..FX_KIND_COUNT as u32 {
            let mut fx = Fx::new(0);
            fx.play(k, 1.0, 0.0, 0.0, 0).ok();
            let d = kind_duration_ms(k as usize);
            let peak = run(&mut fx, 0, d - 1)
                .iter()
                .map(|(l, _)| l.amp_low.max(l.amp_high))
                .fold(0.0, f32::max);
            assert!(peak > 0.0, "kind {k} silent");
            for (l, r) in run(&mut fx, d + 5, d + 60) {
                assert_eq!(
                    (l.amp_low, l.amp_high, r.amp_low, r.amp_high),
                    (0.0, 0.0, 0.0, 0.0),
                    "kind {k}"
                );
            }
        }
    }

    #[test]
    fn pan_left_quiets_right() {
        let mut fx = Fx::new(0);
        fx.play(FX_THUD, 1.0, -1.0, 0.0, 0).ok();
        let (l, r) = fx.mix(0, None, None);
        assert!(l.amp_low > 0.0 && r.amp_low <= 0.15 * l.amp_low + 1e-6);
    }

    #[test]
    fn full_game_stays_clamped() {
        let g = RenHdSideSample {
            amp_low: 1.0,
            freq_low: 100.0,
            amp_high: 1.0,
            freq_high: 300.0,
        };
        let mut fx = Fx::new(0);
        for _ in 0..4 {
            fx.play(FX_THUD, 1.0, 0.0, 0.0, 0).ok();
        }
        let (l, r) = fx.mix(5, Some(g), Some(g));
        assert!(l.amp_low <= 1.0 && l.amp_high <= 1.0 && r.amp_low <= 1.0 && r.amp_high <= 1.0);
    }

    #[test]
    fn thirteenth_voice_drops_oldest() {
        let mut fx = Fx::new(0);
        let first = fx.play(FX_COLLAPSE, 1.0, 0.0, 0.0, 0).unwrap();
        for _ in 0..12 {
            fx.play(FX_COLLAPSE, 1.0, 0.0, 0.0, 1).ok();
        }
        assert_eq!(fx.active_voices(), MAX_VOICES);
        assert!(fx.voices.iter().all(|v| v.id != first));
    }

    #[test]
    fn repeat_decay_floors_at_65_percent_and_exempts_hits() {
        let mut fx = Fx::new(0);
        for i in 0..12 {
            fx.play(FX_TAP, 1.0, 0.0, -1.0, i * 10).ok();
        }
        let last = fx
            .voices
            .iter()
            .filter(|v| v.active)
            .map(|v| v.strength)
            .fold(1.0, f32::min);
        assert!((last - REPEAT_FLOOR).abs() < 1e-6);
        let mut fx = Fx::new(0);
        for i in 0..6 {
            fx.play(FX_HIT_TAKEN, 1.0, 0.0, -1.0, i * 10).ok();
        }
        assert!(fx
            .voices
            .iter()
            .filter(|v| v.active)
            .all(|v| v.strength == 1.0));
        // outside the 2 s window, recover
        let mut fx = Fx::new(0);
        fx.play(FX_TAP, 1.0, 0.0, -1.0, 0).ok();
        fx.play(FX_TAP, 1.0, 0.0, -1.0, 10).ok();
        fx.play(FX_TAP, 1.0, 0.0, -1.0, 5000).ok();
        assert!(fx
            .voices
            .iter()
            .any(|v| v.start == 5000 && v.strength == 1.0));
    }

    #[test]
    fn loop_fades_in_and_out() {
        let mut fx = Fx::new(0);
        assert!(fx.loop_set(LOOP_TENSION, 1.0, 0.0, 0).is_ok());
        let mut peak = 0.0f32;
        for t in (0..=100).step_by(5) {
            peak = peak.max(fx.mix(t, None, None).0.amp_low);
        }
        assert!(peak > 0.0);
        fx.loop_set(LOOP_TENSION, 0.0, 0.0, 0).unwrap();
        let (l, _) = fx.mix(100 + 300, None, None);
        assert_eq!(l.amp_low, 0.0);
        assert_eq!(fx.loop_set(99, 1.0, 0.0, 0), Err(FxErr::Invalid));
    }

    fn peak(fx: &mut Fx, from: u32, to: u32) -> f32 {
        run(fx, from, to)
            .iter()
            .map(|(l, r)| l.amp_low.max(l.amp_high).max(r.amp_low).max(r.amp_high))
            .fold(0.0, f32::max)
    }

    #[test]
    fn suspend_clears_within_30ms_and_swallows_play() {
        let mut fx = Fx::new(0);
        fx.play(FX_COLLAPSE, 1.0, 0.0, 0.0, 0).unwrap();
        fx.loop_set(LOOP_WIND, 1.0, 0.0, 0).unwrap();
        run(&mut fx, 0, 100);
        fx.state(STATE_SUSPEND, 100);
        assert_eq!(peak(&mut fx, 130, 400), 0.0);
        assert_eq!(fx.play(FX_THUD, 1.0, 0.0, 1.0, 200), Err(FxErr::Dropped));
        assert_eq!(fx.loop_set(LOOP_WIND, 1.0, 0.0, 0), Err(FxErr::Dropped));
        assert_eq!(fx.take_trigger_pulse(0, 300), None);
        fx.state(0, 500);
        assert_eq!(peak(&mut fx, 505, 800), 0.0, "loop must not resume");
    }

    #[test]
    fn front_routes_trigger_pulses() {
        let mut fx = Fx::new(0);
        fx.play(FX_THUD, 1.0, 0.0, -0.8, 0).unwrap();
        assert_eq!(fx.take_trigger_pulse(0, 1000), None);
        fx.play(FX_THUD, 1.0, 0.0, 0.1, 0).unwrap();
        assert_eq!(fx.take_trigger_pulse(1, 1000), None);
        fx.play(FX_TAP, 1.0, 0.0, 1.0, 0).unwrap();
        assert_eq!(fx.take_trigger_pulse(0, 1000), None, "TAP not impact");
        let mut fx = Fx::new(0);
        fx.play(FX_THUD, 1.0, 0.0, 1.0, 0).unwrap();
        assert!((fx.take_trigger_pulse(0, 0).unwrap() - 1.0).abs() < 1e-6);
        // back is louder in the palm than front
        let mut a = Fx::new(0);
        a.play(FX_THUD, 1.0, 0.0, -1.0, 0).unwrap();
        let mut b = Fx::new(0);
        b.play(FX_THUD, 1.0, 0.0, 1.0, 0).unwrap();
        assert!(a.mix(0, None, None).0.amp_low > b.mix(0, None, None).0.amp_low);
    }

    #[test]
    fn pulses_spaced_80ms_and_loops_make_none() {
        let mut fx = Fx::new(0);
        fx.play(FX_THUD, 1.0, 0.0, 1.0, 0).unwrap();
        fx.play(FX_HIT_TAKEN, 1.0, 0.0, 1.0, 0).unwrap();
        assert!(fx.take_trigger_pulse(0, 0).is_some());
        assert_eq!(fx.take_trigger_pulse(0, 79), None);
        assert!(fx.take_trigger_pulse(0, 80).is_some());
        let mut fx = Fx::new(0);
        for k in 0..LOOP_COUNT as u32 {
            fx.loop_set(k, 1.0, 0.0, 0).unwrap();
        }
        run(&mut fx, 0, 2000);
        assert_eq!(
            (
                fx.take_trigger_pulse(0, 2000),
                fx.take_trigger_pulse(1, 2000)
            ),
            (None, None)
        );
    }

    #[test]
    fn flags_cooldowns_xbox() {
        let mut fx = Fx::new(0);
        fx.play(FX_HEAL, 1.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(fx.play(FX_HEAL, 1.0, 0.0, 0.0, 599), Err(FxErr::Dropped));
        assert!(fx.play(FX_HEAL, 1.0, 0.0, 0.0, 600).is_ok());
        assert!(fx.play(FX_DRY, 1.0, 0.0, 0.0, 0).is_ok());
        assert!(fx.play(FX_DRY, 1.0, 0.0, 0.0, 199).is_err());
        fx.state(STATE_HANDS_BUSY, 0);
        assert_eq!(fx.play(FX_SWEEP, 1.0, 0.0, 0.0, 0), Err(FxErr::Dropped));
        assert!(fx.play(FX_THUD, 1.0, 0.0, 0.0, 0).is_ok());
        let mut x = Fx::new(FAMILY_XBOX);
        x.play(FX_TAP, 1.0, 0.0, 0.0, 0).unwrap();
        let (l, _) = x.mix(0, None, None);
        assert_eq!(l.amp_high, 0.0);
        let mut w = Fx::new(0);
        w.state(STATE_UNDERWATER, 0);
        w.play(FX_TAP, 1.0, 0.0, 0.0, 0).unwrap();
        let mut d = Fx::new(0);
        d.play(FX_TAP, 1.0, 0.0, 0.0, 0).unwrap();
        assert!(w.mix(0, None, None).0.amp_high < d.mix(0, None, None).0.amp_high);
    }

    #[test]
    fn gate_and_settle() {
        let mut fx = Fx::new(0);
        assert!(fx.gate(1, 100, 0));
        assert!(!fx.gate(1, 100, 99));
        assert!(fx.gate(1, 100, 100));
        assert!(fx.gate(2, 100, 100));
        assert_eq!(fx.settle(7, 0, 50, 0), 0);
        assert_eq!(fx.settle(7, 1, 50, 100), 0);
        assert_eq!(fx.settle(7, 1, 50, 149), 0);
        assert_eq!(fx.settle(7, 1, 50, 150), 1);
        // flicker resets the hold
        assert_eq!(fx.settle(7, 2, 50, 200), 1);
        assert_eq!(fx.settle(7, 3, 50, 240), 1);
        assert_eq!(fx.settle(7, 3, 50, 289), 1);
        assert_eq!(fx.settle(7, 3, 50, 290), 3);
        // overflow: no error, gate passes, settle echoes
        for k in 100..164 {
            fx.gate(k, 1000, 0);
            fx.settle(k, 5, 1000, 0);
        }
        assert!(fx.gate(999, 1000, 1));
        assert_eq!(fx.settle(999, 42, 1000, 1), 42);
    }

    #[test]
    fn grab_watchdog() {
        let mut fx = Fx::new(0);
        assert!(fx.grab(true, 0.8, 0));
        assert_eq!(fx.take_trigger_hold(1499), Some(0.8));
        fx.grab(true, 0.8, 1400); // no extension
        assert_eq!(fx.take_trigger_hold(1500), None);
        fx.grab(true, 0.8, 1600); // locked until on=0
        assert_eq!(fx.take_trigger_hold(1600), None);
        fx.grab(false, 0.0, 1700);
        fx.grab(true, 0.5, 1800);
        assert_eq!(fx.take_trigger_hold(1900), Some(0.5));
        fx.grab(false, 0.0, 1900);
        assert_eq!(fx.take_trigger_hold(1900), None);
        fx.grab(true, 0.5, 2000);
        fx.state(STATE_SUSPEND, 2100);
        assert_eq!(fx.take_trigger_hold(2100), None);
        assert!(!fx.grab(true, 0.5, 2200));
    }

    fn tuned_fx(json: Option<&str>, tag: &str) -> Fx {
        let dir = std::env::temp_dir().join(format!("fx-tune-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join(tuning::TUNING_FILE);
        let _ = std::fs::remove_file(&f);
        if let Some(j) = json {
            std::fs::write(&f, j).unwrap();
        }
        let mut fx = Fx::new(0);
        fx.set_tuning_dir(Some(dir));
        fx
    }

    fn tpeak(fx: &mut Fx, kind: u32) -> (f32, u32) {
        let id = fx.play(kind, 0.5, 0.0, 0.0, 0);
        if id.is_err() {
            return (0.0, 0);
        }
        let mut last = 0;
        let mut p = 0.0f32;
        for t in (0..4000).step_by(5) {
            let (l, _) = fx.mix(t, None, None);
            let a = l.amp_low.max(l.amp_high);
            p = p.max(a);
            if a > 0.0 {
                last = t;
            }
        }
        (p, last)
    }

    #[test]
    fn tuning_absent_is_factory_table() {
        let mut a = tuned_fx(None, "none");
        let mut b = Fx::new(0);
        b.set_tuning_dir(Some(std::env::temp_dir().join("fx-tune-nowhere")));
        assert_eq!(tpeak(&mut a, FX_THUD), tpeak(&mut b, FX_THUD));
    }

    #[test]
    fn tuning_gain_zero_mutes_and_scale_stretches() {
        let mut base = tuned_fx(None, "base");
        let (p0, end0) = tpeak(&mut base, FX_THUD);
        let mut off = tuned_fx(Some(r#"{"THUD":{"gain":0}}"#), "off");
        assert_eq!(tpeak(&mut off, FX_THUD).0, 0.0);
        assert!(tpeak(&mut off, FX_TAP).0 > 0.0);
        let mut big = tuned_fx(Some(r#"{ "thud": { "gain": 2, "ms_scale": 2 } }"#), "big");
        let (p1, end1) = tpeak(&mut big, FX_THUD);
        assert!(p1 > p0 && end1 > end0 * 3 / 2);
    }

    #[test]
    fn tuning_broken_file_keeps_old_values() {
        let mut fx = tuned_fx(Some(r#"{"THUD":{"gain":0}}"#), "bad");
        assert!(fx.play(FX_THUD, 1.0, 0.0, 0.0, 0).is_err());
        let f = fx.tuning_dir.clone().unwrap().join(tuning::TUNING_FILE);
        std::fs::write(&f, "{ not json").unwrap();
        // force a different mtime without sleeping
        let t = std::time::SystemTime::now() + std::time::Duration::from_secs(5);
        std::fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(t)
            .unwrap();
        assert!(
            fx.play(FX_THUD, 1.0, 0.0, 0.0, 2000).is_err(),
            "old gain 0 kept"
        );
        assert!(fx.take_tuning_error());
        assert!(!fx.take_tuning_error());
    }

    #[test]
    fn tuning_parse_cases() {
        assert!(tuning::parse("{}").is_some());
        assert!(
            tuning::parse(r#"{"LOOP_WIND":{"gain":0.5,"x":1}}"#)
                .unwrap()
                .loop_gain[0]
                == 0.5
        );
        assert!(tuning::parse(r#"{"THUD":{"gain":}}"#).is_none());
        assert!(tuning::parse(r#"{"THUD":{"gain":1}} x"#).is_none());
    }

    #[test]
    fn priority_tiers_duck_t2_and_cut_t1() {
        // T2 alone cuts T1 (PICKUP) to 0.0.
        let mut with_t2 = Fx::new(0);
        with_t2.play(FX_HIT_DEALT, 1.0, 0.0, 0.0, 0).unwrap();
        with_t2.play(FX_PICKUP, 1.0, 0.0, 0.0, 0).unwrap();
        let mut only_t2 = Fx::new(0);
        only_t2.play(FX_HIT_DEALT, 1.0, 0.0, 0.0, 0).unwrap();
        assert_eq!(with_t2.mix(10, None, None), only_t2.mix(10, None, None));

        // T3 cuts T1 (LOOP_RAIN) to 0.0 and ducks T2 (HIT_DEALT) <= 0.25.
        let mut solo_t2 = Fx::new(0);
        solo_t2.play(FX_HIT_DEALT, 1.0, 0.0, 0.0, 0).unwrap();
        let solo_hi = solo_t2.mix(10, None, None).0.amp_high;

        let mut ducked = Fx::new(0);
        ducked.play(FX_HIT_DEALT, 1.0, 0.0, 0.0, 0).unwrap();
        ducked.play(FX_COLLAPSE, 1.0, 0.0, 0.0, 0).unwrap(); // T3 (low-only, so amp_high comes from T2)
        ducked.loop_set(LOOP_RAIN, 1.0, 0.0, 0).unwrap();
        let (l, _) = ducked.mix(10, None, None);
        assert!(
            l.amp_high <= solo_hi * 0.25 + 1e-6,
            "expected T2 ducked <= 25%, got {} vs {}",
            l.amp_high,
            solo_hi
        );
    }

    #[test]
    fn rain_loop_is_sparse_droplets() {
        let k = LOOP_RAIN as usize;
        let (mut drops, mut run_ms, mut prev) = (0, 0, false);
        for t in 0..10_000u32 {
            let (la, _, ha, _) = loop_wave(k, 1.0, t);
            assert_eq!(la, 0.0, "rain low band must stay 0");
            let on = ha > 0.0;
            if on && !prev {
                drops += 1;
            }
            run_ms = if on { run_ms + 1 } else { 0 };
            assert!(run_ms <= 20, "droplet longer than 20 ms at {t}");
            prev = on;
            assert_eq!(loop_wave(k, 0.0, t), (0.0, 0.0, 0.0, 0.0));
        }
        assert!(
            (40..=140).contains(&drops),
            "drops in 10 s at level 1: {drops}"
        );
    }

    #[test]
    fn hit_dealt_is_crisp_60ms() {
        assert!(kind_duration_ms(FX_HIT_DEALT as usize) <= 65);
        let mut fx = Fx::new(0);
        fx.play(FX_HIT_DEALT, 1.0, 0.0, 0.0, 0).unwrap();
        assert!(fx.mix(10, None, None).0.amp_low > 0.0);
        let (l, r) = fx.mix(70, None, None);
        assert_eq!(
            (l.amp_low, l.amp_high, r.amp_low, r.amp_high),
            (0.0, 0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn fatigue_limiter_compresses_after_15s_and_recovers_after_1s_silence() {
        let mut fx = Fx::new(0);
        fx.loop_set(LOOP_ENGINE, 1.0, 0.0, 0).unwrap();
        let game = RenHdSideSample {
            amp_low: 0.4,
            freq_low: 80.0,
            amp_high: 0.0,
            freq_high: 320.0,
        };
        let mut t = 0u32;
        while t <= 1000 {
            fx.mix(t, None, None);
            t += 5;
        }
        let baseline = fx.mix(t, None, None).0.amp_low;
        assert!(baseline > 0.0);

        while t <= 17_000 {
            t += 5;
            fx.mix(t, None, None);
        }
        let compressed = fx.mix(t, None, None).0.amp_low;
        assert!(
            (compressed - baseline * 0.5).abs() < 0.05,
            "expected ~50% compression after 15s, baseline={baseline} compressed={compressed}"
        );

        // Raw game rumble is never scaled by fatigue limiter when FX stops.
        fx.loop_set(LOOP_ENGINE, 0.0, 0.0, t).unwrap();
        for _ in 0..800 {
            t += 5;
            let (gl, _) = fx.mix(t, Some(game), Some(game));
            assert!(gl.amp_low >= 0.4 - 1e-6);
        }
        assert!((fx.fatigue_scale - 1.0).abs() < 1e-5);
    }

    #[test]
    fn tone_attack_sustain_release_timeout_xbox_and_no_triggers() {
        let mut fx = Fx::new(0);
        fx.state(STATE_SUSPEND, 0);
        fx.tone(0.10, 220.0, 0.22, 440.0, 0.75, 0);
        let m5 = fx.mix(5, None, None);
        assert!(m5.1.amp_high > 0.0 && m5.1.amp_high < 0.22);
        fx.mix(10, None, None);
        fx.mix(15, None, None);
        let m20 = fx.mix(20, None, None);
        assert!((m20.1.amp_high - 0.22).abs() < 1e-5);
        assert!(m20.0.amp_high < m20.1.amp_high);
        assert_eq!(fx.take_trigger_pulse(0, 20), None);
        assert_eq!(fx.take_trigger_pulse(1, 20), None);
        assert_eq!(fx.take_trigger_hold(20), None);

        // Release ramps down to 0 cleanly within ~50 ms.
        fx.tone(0.0, 0.0, 0.0, 0.0, 0.0, 25);
        for t in (25..=80).step_by(5) {
            fx.mix(t, None, None);
        }
        assert_eq!(fx.mix(85, None, None).1.amp_high, 0.0);

        // 1.8 s watchdog cuts stuck note.
        fx.tone(0.10, 220.0, 0.22, 440.0, 0.0, 100);
        for t in (100..=1960).step_by(5) {
            fx.mix(t, None, None);
        }
        assert_eq!(fx.mix(1965, None, None).0.amp_high, 0.0);

        // Hard mute silences tone immediately.
        fx.tone(0.10, 220.0, 0.22, 440.0, 0.0, 2000);
        for t in (2000..=2025).step_by(5) {
            fx.mix(t, None, None);
        }
        fx.state(STATE_HARD_MUTE, 2030);
        for t in (2030..=2070).step_by(5) {
            fx.mix(t, None, None);
        }
        assert_eq!(fx.mix(2075, None, None).0.amp_high, 0.0);

        // Xbox silences tone completely.
        let mut xb = Fx::new(FAMILY_XBOX);
        xb.tone(0.10, 220.0, 0.22, 440.0, 0.0, 0);
        for t in (0..=25).step_by(5) {
            let (l, r) = xb.mix(t, None, None);
            assert_eq!(
                (l.amp_low, l.amp_high, r.amp_low, r.amp_high),
                (0.0, 0.0, 0.0, 0.0)
            );
        }
    }

    #[test]
    fn curated_bypasses_suspend_but_not_hard_mute_and_never_pulses_triggers() {
        let mut fx = Fx::new(0);
        fx.state(STATE_SUSPEND, 0);
        assert_eq!(fx.play(FX_THUD, 1.0, 0.0, 1.0, 10), Err(FxErr::Dropped));
        assert!(fx.play_curated(FX_SHIMMER, 0.30, 0.0, 10).is_ok());
        assert!(fx.loop_set_curated(LOOP_RAIN, 0.65, 0.0, 10).is_ok());
        assert_eq!(fx.take_trigger_pulse(0, 10), None);
        assert_eq!(fx.take_trigger_pulse(1, 10), None);
        assert!(fx.mix(20, None, None).0.amp_high > 0.0);

        fx.state(STATE_SUSPEND | STATE_HARD_MUTE, 30);
        assert_eq!(
            fx.play_curated(FX_SHIMMER, 0.30, 0.0, 40),
            Err(FxErr::Dropped)
        );
        assert_eq!(peak(&mut fx, 60, 120), 0.0);
    }

    #[test]
    fn surface_kinds_energy_dominant_freq_and_duration() {
        assert_eq!(FX_KIND_COUNT, 40);
        assert_eq!(LOOP_COUNT, 9);
        // (kind, expected_dominant_is_hi, freq_min_hz, freq_max_hz) expected bands per surface kind.
        let cases: [(u32, bool, f32, f32); 9] = [
            (FX_STEP_GRASS, true, 215.0, 245.0),
            (FX_STEP_SAND, true, 180.0, 210.0),
            (FX_STEP_WATER, false, 62.0, 70.0),
            (FX_STEP_METAL, true, 140.0, 320.0),
            (FX_STEP_WOOD, false, 80.0, 86.0),
            (FX_STEP_ICE, true, 170.0, 480.0),
            (FX_STEP_SNOW, false, 58.0, 62.0),
            (FX_STEP_MUD, false, 48.0, 52.0),
            (FX_STEP_STONE, true, 140.0, 147.0),
        ];
        for (kind, expect_hi, fmin, fmax) in cases {
            let dur = kind_duration_ms(kind as usize);
            assert!(dur > 0 && dur <= 250, "kind {kind} dur={dur}");
            assert_eq!(KINDS[kind as usize].tier, Tier::T1, "kind {kind} not T1");
            assert_eq!(kind_cooldown(kind as usize), 0, "kind {kind} cooldown");
            let mut energy = 0.0f32;
            let mut best_amp = 0.0f32;
            let mut dom_hz = 0.0f32;
            let mut dom_is_hi = false;
            for t in 0..dur {
                let (la, lf, ha, hf) = eval(kind as usize, t as f32);
                energy += la * la + ha * ha;
                if la > best_amp {
                    best_amp = la;
                    dom_hz = lf;
                    dom_is_hi = false;
                }
                if ha > best_amp {
                    best_amp = ha;
                    dom_hz = hf;
                    dom_is_hi = true;
                }
            }
            assert!(energy > 0.01, "kind {kind} energy={energy}");
            assert_eq!(dom_is_hi, expect_hi, "kind {kind} band mismatch");
            assert!(
                dom_hz >= fmin * 0.95 && dom_hz <= fmax * 1.05,
                "kind {kind} dom_hz={dom_hz} outside [{}, {}]",
                fmin * 0.95,
                fmax * 1.05
            );
        }
    }

    #[test]
    fn ice_slide_and_wade_loops_behave_and_yield_to_t3() {
        assert_eq!(loop_tier(LOOP_ICE_SLIDE as usize), Tier::T1);
        assert_eq!(loop_tier(LOOP_WADE as usize), Tier::T1);

        // ICE_SLIDE: hi 177 Hz base + 480 Hz scrape every 400 ms for 20 ms.
        assert_eq!(
            loop_wave(LOOP_ICE_SLIDE as usize, 0.0, 50),
            (0.0, 0.0, 0.0, 0.0)
        );
        let (la, _, ha, hf) = loop_wave(LOOP_ICE_SLIDE as usize, 1.0, 50);
        assert_eq!(la, 0.0);
        assert!((hf - 177.0).abs() < 1e-3 && (0.13..=0.21).contains(&ha));
        let (la_s, _, ha_s, hf_s) = loop_wave(LOOP_ICE_SLIDE as usize, 1.0, 405);
        assert_eq!(la_s, 0.0);
        assert!((hf_s - 480.0).abs() < 1e-3 && ha_s > ha);

        // WADE: lo 62 Hz oscillating at 700 ms period.
        assert_eq!(loop_wave(LOOP_WADE as usize, 0.0, 50), (0.0, 0.0, 0.0, 0.0));
        let (w_la, w_lf, w_ha, _) = loop_wave(LOOP_WADE as usize, 1.0, 175);
        assert_eq!(w_ha, 0.0);
        assert!((w_lf - 62.0).abs() < 1e-3 && (0.14..=0.26).contains(&w_la));

        // T3 SLAM cuts both T1 loops to 0.
        for lk in [LOOP_ICE_SLIDE, LOOP_WADE] {
            let mut with_loop = Fx::new(0);
            with_loop.loop_set(lk, 1.0, 0.0, 0).unwrap();
            run(&mut with_loop, 0, 100);
            with_loop.play(FX_SLAM, 1.0, 0.0, -1.0, 100).unwrap();
            let mut slam_only = Fx::new(0);
            slam_only.play(FX_SLAM, 1.0, 0.0, -1.0, 100).unwrap();
            assert_eq!(
                with_loop.mix(120, None, None),
                slam_only.mix(120, None, None),
                "loop {lk} not cut by SLAM"
            );
        }
    }

    #[test]
    fn surface_steps_are_t1_cut_by_slam_t3() {
        for kind in FX_STEP_GRASS..=FX_STEP_STONE {
            let mut both = Fx::new(0);
            both.play(FX_SLAM, 1.0, 0.0, -1.0, 0).unwrap();
            both.play(kind, 1.0, 0.0, -1.0, 0).unwrap();
            let mut slam = Fx::new(0);
            slam.play(FX_SLAM, 1.0, 0.0, -1.0, 0).unwrap();
            for t in (0..=150).step_by(5) {
                assert_eq!(
                    both.mix(t, None, None),
                    slam.mix(t, None, None),
                    "surface kind {kind} leaked past SLAM at t={t}"
                );
            }
        }
    }

    #[test]
    fn surface_steps_mix_nonzero_across_all_families() {
        use crate::device::{
            FAMILY_DUALSENSE, FAMILY_DUALSENSE_EDGE, FAMILY_STEAM, FAMILY_SWITCH1, FAMILY_SWITCH2,
            FAMILY_XBOX,
        };
        use crate::xbox::{XboxRumbleMapper, XboxRumbleTuning};

        let families = [
            FAMILY_SWITCH1,
            FAMILY_SWITCH2,
            FAMILY_DUALSENSE,
            FAMILY_DUALSENSE_EDGE,
            FAMILY_XBOX,
            FAMILY_STEAM,
        ];
        for fam in families {
            for kind in FX_STEP_GRASS..=FX_STEP_STONE {
                let mut fx = Fx::new(fam);
                fx.play(kind, 1.0, 0.0, -1.0, 0).unwrap();
                let dur = kind_duration_ms(kind as usize);
                let mut peak_lo = 0.0f32;
                let mut peak_hi = 0.0f32;
                let mut ds4 = XboxRumbleMapper::new(false, XboxRumbleTuning::default());
                ds4.set_two_motor(true);
                let mut ds4_peak = 0u16;
                for t in (0..dur).step_by(5) {
                    let (l, r) = fx.mix(t, None, None);
                    peak_lo = peak_lo.max(l.amp_low).max(r.amp_low);
                    peak_hi = peak_hi.max(l.amp_high).max(r.amp_high);
                    if fam == FAMILY_XBOX {
                        assert_eq!(l.amp_high, 0.0, "xbox kind {kind} leaked high band");
                        assert_eq!(r.amp_high, 0.0, "xbox kind {kind} leaked high band");
                        let us = t as i64 * 1000;
                        ds4.push_half_sample(
                            us,
                            false,
                            l.amp_low,
                            l.freq_low,
                            l.amp_high,
                            l.freq_high,
                        );
                        ds4.push_half_sample(
                            us,
                            true,
                            r.amp_low,
                            r.freq_low,
                            r.amp_high,
                            r.freq_high,
                        );
                        if let Some(m) = ds4.tick(us) {
                            ds4_peak = ds4_peak.max(m[0]).max(m[1]);
                        }
                    }
                }
                if fam == FAMILY_XBOX {
                    // Shared Xbox rule drops the high band; hi-only steps (like TAP) stay silent.
                    let hi_only = matches!(kind, FX_STEP_GRASS | FX_STEP_METAL | FX_STEP_ICE);
                    if hi_only {
                        assert_eq!(
                            peak_lo.max(peak_hi),
                            0.0,
                            "xbox hi-only step kind {kind} expected zero mix"
                        );
                    } else {
                        assert!(peak_lo > 0.0, "xbox lo step kind {kind} produced zero mix");
                        assert!(ds4_peak > 0, "DS4 two-motor kind {kind} produced zero grip");
                    }
                } else {
                    assert!(
                        peak_lo.max(peak_hi) > 0.0,
                        "family {fam} kind {kind} produced zero mix"
                    );
                }
            }
        }
    }

    #[test]
    fn light_tap_is_short_t2_not_impact() {
        assert_eq!(KINDS[FX_IMP_LIGHT_TAP as usize].tier, Tier::T2);
        assert!(!is_impact(FX_IMP_LIGHT_TAP));
        let dur = kind_duration_ms(FX_IMP_LIGHT_TAP as usize);
        assert!((60..=250).contains(&dur), "dur={dur}");
        let mut fx = Fx::new(0);
        fx.play(FX_IMP_LIGHT_TAP, 1.0, 0.0, 0.0, 0).unwrap();
        let (l, _) = fx.mix(0, None, None);
        assert!(l.amp_low > 0.1 && l.amp_high == 0.0);
        assert!((92.8..=102.6).contains(&l.freq_low));
    }

    #[test]
    fn hail_loop_is_t1_high_band_sparse_and_pure() {
        assert_eq!(loop_tier(LOOP_HAIL as usize), Tier::T1);
        assert_eq!(loop_wave(LOOP_HAIL as usize, 0.0, 12), (0.0, 0.0, 0.0, 0.0));
        let mut active_ms = 0u32;
        for t in 0..20_000 {
            let (la, _, ha, hf) = loop_wave(LOOP_HAIL as usize, 1.0, t);
            assert_eq!(la, 0.0);
            if ha > 0.0 {
                active_ms += 1;
                assert!((200.0..=450.0).contains(&hf), "hz={hf}");
            }
        }
        assert!(active_ms > 100 && active_ms < 5000, "active_ms={active_ms}");
    }

    #[test]
    fn moment_kinds_true_strength_flag_errors_and_no_repeat_decay() {
        assert_eq!(FX_MOMENT, 0x100);
        // Expected (kind, tier, t=0 low amp, t=0 high amp).
        let cases: [(u32, Tier, f32, f32); 5] = [
            (FX_MOMENT_CHARGE, Tier::T2, 0.005, 0.005),
            (FX_MOMENT_SPLASH, Tier::T2, 0.22, 0.24),
            (FX_MOMENT_CLOTH, Tier::T2, 0.32, 0.20),
            (FX_MOMENT_BLAST, Tier::T3, 0.72, 0.32),
            (FX_MOMENT_FIRE, Tier::T3, 0.78, 0.28),
        ];
        for (kind, tier, lo0, hi0) in cases {
            assert_eq!(KINDS[kind as usize].tier, tier, "kind {kind} tier");
            assert!(KINDS[kind as usize].no_repeat_decay, "kind {kind} repeat");
            let mut fx = Fx::new(0);
            fx.play(kind, 1.0, 0.0, 0.0, 0).unwrap();
            assert!(fx.voices.iter().any(|v| v.active && v.moment));
            let (l, r) = fx.mix(0, None, None);
            assert!(
                (l.amp_low - lo0).abs() < 1e-6 && (l.amp_high - hi0).abs() < 1e-6,
                "kind {kind}: got ({}, {}), want ({lo0}, {hi0})",
                l.amp_low,
                l.amp_high
            );
            assert_eq!((l.amp_low, l.amp_high), (r.amp_low, r.amp_high));
        }

        // Front = 1.0 still keeps full strength for moment kinds.
        let mut blast = Fx::new(0);
        blast.play(FX_MOMENT_BLAST, 1.0, 0.0, 1.0, 0).unwrap();
        assert!((blast.mix(0, None, None).0.amp_low - 0.72).abs() < 1e-6);

        // Linear and DecayAm envelopes use segment-local time.
        let (la, lf, _, _) = eval(FX_MOMENT_BLAST as usize, 70.0);
        assert!((la - 0.72 * 0.5).abs() < 1e-6 && (lf - 115.0).abs() < 1e-4);
        let expected_da = 0.17
            * (1.0 - 17.5 / 300.0)
            * (0.65 + 0.35 * (std::f32::consts::TAU * 17.5 / 70.0).sin());
        let (cla, _, _, _) = eval(FX_MOMENT_CLOTH as usize, 107.5);
        assert!(
            (cla - expected_da).abs() < 1e-6,
            "got {cla}, want {expected_da}"
        );
        // Hold stays level across the segment.
        let (hlo, hflo, hla, hlf) = eval(FX_MOMENT_CHARGE as usize, 370.0);
        assert!(
            (hlo - 0.7).abs() < 1e-6
                && (hflo - 160.0).abs() < 1e-4
                && (hla - 0.7).abs() < 1e-6
                && (hlf - 346.0).abs() < 1e-4,
            "got ({hlo}, {hflo}, {hla}, {hlf})"
        );

        // TAP with FX_MOMENT at 0.175 matches unflagged TAP at 0.35 when front = 0.
        let mut flagged = Fx::new(0);
        let mut plain = Fx::new(0);
        flagged
            .play(FX_TAP | FX_MOMENT, 0.175, 0.0, 0.0, 0)
            .unwrap();
        plain.play(FX_TAP, 0.35, 0.0, 0.0, 0).unwrap();
        for t in (0..=60).step_by(5) {
            assert_eq!(flagged.mix(t, None, None), plain.mix(t, None, None));
        }
        let mut curated = Fx::new(0);
        curated
            .play_curated(FX_TAP | FX_MOMENT, 0.175, 0.0, 0)
            .unwrap();
        let mut plain_c = Fx::new(0);
        plain_c.play_curated(FX_TAP, 0.35, 0.0, 0).unwrap();
        assert_eq!(curated.mix(0, None, None), plain_c.mix(0, None, None));

        // Unknown flag bits and out-of-range kinds are rejected.
        let mut err_fx = Fx::new(0);
        for bad in [
            0x200 | FX_TAP,
            0x80 | FX_MOMENT | FX_TAP,
            FX_MOMENT | FX_KIND_COUNT as u32,
            0xFFFF_FF00,
        ] {
            assert_eq!(err_fx.play(bad, 1.0, 0.0, 0.0, 0), Err(FxErr::Invalid));
            assert_eq!(err_fx.play_curated(bad, 1.0, 0.0, 0), Err(FxErr::Invalid));
        }

        // Repeating MOMENT_CHARGE within 2 s does not decay.
        let mut charge = Fx::new(0);
        for i in 0..8 {
            charge
                .play(FX_MOMENT_CHARGE, 1.0, 0.0, 0.0, i * 100)
                .unwrap();
        }
        assert!(charge
            .voices
            .iter()
            .filter(|v| v.active)
            .all(|v| (v.strength - 1.0).abs() < 1e-6));
    }

    #[test]
    fn xbox_keeps_high_band_only_for_moment_voices() {
        for fam in [FAMILY_XBOX, FAMILY_FLYDIGI] {
            // All five moment kinds keep their exact high band on Xbox/Flydigi.
            for kind in FX_MOMENT_CHARGE..=FX_MOMENT_FIRE {
                let mut xb = Fx::new(fam);
                let mut sw = Fx::new(0);
                xb.play(kind, 1.0, 0.0, 0.0, 0).unwrap();
                sw.play(kind, 1.0, 0.0, 0.0, 0).unwrap();
                let (xl, xr) = xb.mix(0, None, None);
                let (sl, sr) = sw.mix(0, None, None);
                assert!(xl.amp_high > 0.0, "fam {fam} kind {kind} dropped high band");
                assert_eq!((xl.amp_high, xr.amp_high), (sl.amp_high, sr.amp_high));
            }

            // Flagged TAP keeps its high band on Xbox/Flydigi.
            let mut tap_m = Fx::new(fam);
            let mut tap_sw = Fx::new(0);
            tap_m.play(FX_TAP | FX_MOMENT, 0.175, 0.0, 0.0, 0).unwrap();
            tap_sw.play(FX_TAP, 0.35, 0.0, 0.0, 0).unwrap();
            let (ml, mr) = tap_m.mix(0, None, None);
            let (sl, sr) = tap_sw.mix(0, None, None);
            assert!(ml.amp_high > 0.0, "fam {fam} flagged TAP dropped high band");
            assert_eq!((ml.amp_high, mr.amp_high), (sl.amp_high, sr.amp_high));

            // All 35 legacy kinds without FX_MOMENT still drop the high band.
            for kind in 0..FX_MOMENT_CHARGE {
                let mut xb = Fx::new(fam);
                xb.play(kind, 1.0, 0.0, 0.0, 0).unwrap();
                let dur = kind_duration_ms(kind as usize);
                for t in (0..dur).step_by(5) {
                    let (l, r) = xb.mix(t, None, None);
                    assert_eq!(
                        (l.amp_high, r.amp_high),
                        (0.0, 0.0),
                        "fam {fam} legacy kind {kind} leaked high band at t={t}"
                    );
                }
            }

            // Loops and tone still drop the high band on Xbox/Flydigi.
            let mut lp = Fx::new(fam);
            lp.loop_set(LOOP_HAIL, 1.0, 0.0, 0).unwrap();
            lp.tone(0.2, 220.0, 0.4, 440.0, 0.0, 0);
            for t in (0..=500).step_by(5) {
                let (l, r) = lp.mix(t, None, None);
                assert_eq!((l.amp_high, r.amp_high), (0.0, 0.0));
            }
        }
    }
}
