//! Effect kind table: 24 one-shot kinds + 6 continuous layers. Hand-designed values.

#[derive(Clone, Copy)]
pub enum Env {
    Decay,
    Rise,
    Bell,
    /// Bell times a sine amplitude modulation with period `ms`.
    Am(f32),
}

#[derive(Clone, Copy)]
pub struct Seg {
    pub hi: bool,
    pub t: u16,
    pub d: u16,
    pub a: f32,
    pub f0: f32,
    pub f1: f32,
    pub env: Env,
}

const fn lo(t: u16, d: u16, a: f32, f0: f32, f1: f32, env: Env) -> Seg {
    Seg {
        hi: false,
        t,
        d,
        a,
        f0,
        f1,
        env,
    }
}
const fn hi(t: u16, d: u16, a: f32, f0: f32, f1: f32, env: Env) -> Seg {
    Seg {
        hi: true,
        t,
        d,
        a,
        f0,
        f1,
        env,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    T1 = 1,
    T2 = 2,
    T3 = 3,
}

pub struct Kind {
    pub segs: &'static [Seg],
    /// No repeat reduction.
    pub no_repeat_decay: bool,
    /// Pan sweeps to the other side over time.
    pub sweep: bool,
    /// Priority tier (T3 > T2 > T1).
    pub tier: Tier,
}

use Env::*;

const fn k(segs: &'static [Seg], tier: Tier) -> Kind {
    Kind {
        segs,
        no_repeat_decay: false,
        sweep: false,
        tier,
    }
}
const fn kx(segs: &'static [Seg], tier: Tier) -> Kind {
    Kind {
        segs,
        no_repeat_decay: true,
        sweep: false,
        tier,
    }
}

pub const FX_THUD: u32 = 0;
pub const FX_TAP: u32 = 1;
pub const FX_DOUBLE_TAP: u32 = 2;
pub const FX_HIT_TAKEN: u32 = 3;
pub const FX_HIT_DEALT: u32 = 4;
pub const FX_SWEEP: u32 = 5;
pub const FX_SLAM: u32 = 6;
pub const FX_LAND: u32 = 7;
pub const FX_STEP_LIGHT: u32 = 8;
pub const FX_STEP_HEAVY: u32 = 9;
pub const FX_GRIT: u32 = 10;
pub const FX_CHAIN_PULL: u32 = 11;
pub const FX_SNAP: u32 = 12;
pub const FX_DRY: u32 = 13;
pub const FX_PICKUP: u32 = 14;
pub const FX_FANFARE: u32 = 15;
pub const FX_HEAL: u32 = 16;
pub const FX_HEARTBEAT: u32 = 17;
pub const FX_SPLASH: u32 = 18;
pub const FX_RUMBLE_DEEP: u32 = 19;
pub const FX_SHIMMER: u32 = 20;
pub const FX_CRACK: u32 = 21;
pub const FX_COLLAPSE: u32 = 22;
pub const FX_BUZZ: u32 = 23;
pub const FX_LAND_SOFT: u32 = 24;
pub const FX_KIND_COUNT: usize = 25;

pub static KINDS: [Kind; FX_KIND_COUNT] = [
    // THUD
    k(
        &[
            lo(0, 330, 1.0, 48.0, 42.0, Decay),
            hi(0, 40, 0.6, 310.0, 310.0, Decay),
        ],
        Tier::T2,
    ),
    // TAP
    k(&[hi(0, 45, 0.8, 285.0, 285.0, Decay)], Tier::T2),
    // DOUBLE_TAP
    k(
        &[
            hi(0, 45, 0.8, 285.0, 285.0, Decay),
            hi(85, 45, 0.8, 285.0, 285.0, Decay),
        ],
        Tier::T2,
    ),
    // HIT_TAKEN
    kx(
        &[
            lo(0, 380, 1.0, 52.0, 44.0, Decay),
            hi(0, 50, 0.8, 300.0, 300.0, Decay),
            hi(60, 200, 0.35, 230.0, 200.0, Am(35.0)),
        ],
        Tier::T3,
    ),
    // HIT_DEALT
    kx(
        &[
            hi(0, 50, 0.9, 295.0, 260.0, Decay),
            lo(0, 60, 0.75, 65.0, 52.0, Decay),
        ],
        Tier::T2,
    ),
    // SWEEP
    Kind {
        segs: &[hi(0, 150, 0.6, 230.0, 230.0, Bell)],
        no_repeat_decay: true,
        sweep: true,
        tier: Tier::T2,
    },
    // SLAM
    k(
        &[
            lo(0, 30, 0.6, 60.0, 110.0, Rise),
            lo(30, 450, 1.0, 38.0, 34.0, Decay),
        ],
        Tier::T3,
    ),
    // LAND
    k(
        &[
            lo(0, 220, 0.9, 55.0, 45.0, Decay),
            hi(0, 200, 0.4, 205.0, 205.0, Am(22.0)),
        ],
        Tier::T2,
    ),
    // STEP_LIGHT
    k(&[lo(0, 45, 0.35, 70.0, 60.0, Decay)], Tier::T1),
    // STEP_HEAVY
    k(
        &[
            lo(0, 180, 0.8, 50.0, 45.0, Decay),
            hi(0, 60, 0.45, 350.0, 330.0, Decay),
        ],
        Tier::T1,
    ),
    // GRIT
    k(
        &[
            hi(0, 30, 0.5, 180.0, 180.0, Bell),
            hi(90, 30, 0.5, 240.0, 240.0, Bell),
            hi(150, 30, 0.5, 205.0, 205.0, Bell),
            hi(310, 30, 0.5, 255.0, 255.0, Bell),
            hi(400, 30, 0.5, 190.0, 190.0, Bell),
            hi(520, 30, 0.5, 225.0, 225.0, Bell),
            hi(610, 30, 0.5, 250.0, 250.0, Bell),
            hi(760, 30, 0.5, 215.0, 215.0, Bell),
        ],
        Tier::T1,
    ),
    // CHAIN_PULL
    k(
        &[
            lo(0, 50, 0.3, 70.0, 70.0, Bell),
            lo(120, 50, 0.4, 70.0, 70.0, Bell),
            lo(230, 50, 0.5, 72.0, 72.0, Bell),
            lo(330, 50, 0.6, 74.0, 74.0, Bell),
            lo(420, 50, 0.7, 76.0, 76.0, Bell),
            lo(500, 50, 0.8, 78.0, 78.0, Bell),
            lo(570, 50, 0.9, 80.0, 80.0, Bell),
            lo(640, 50, 1.0, 82.0, 82.0, Bell),
        ],
        Tier::T2,
    ),
    // SNAP
    k(
        &[
            hi(0, 120, 1.0, 380.0, 160.0, Decay),
            lo(0, 230, 0.8, 60.0, 45.0, Decay),
        ],
        Tier::T2,
    ),
    // DRY
    k(&[hi(0, 25, 0.7, 380.0, 380.0, Decay)], Tier::T2),
    // PICKUP
    kx(
        &[
            hi(0, 50, 0.6, 220.0, 220.0, Decay),
            hi(60, 50, 0.6, 260.0, 260.0, Decay),
            hi(120, 70, 0.6, 310.0, 310.0, Decay),
        ],
        Tier::T1,
    ),
    // FANFARE
    k(
        &[
            hi(0, 700, 0.5, 120.0, 280.0, Rise),
            hi(750, 80, 0.9, 300.0, 300.0, Decay),
            hi(870, 80, 0.9, 300.0, 300.0, Decay),
            hi(990, 160, 1.0, 300.0, 300.0, Decay),
        ],
        Tier::T3,
    ),
    // HEAL
    k(
        &[
            hi(0, 90, 0.5, 190.0, 190.0, Bell),
            hi(100, 90, 0.5, 220.0, 220.0, Bell),
            hi(200, 100, 0.5, 255.0, 255.0, Bell),
        ],
        Tier::T2,
    ),
    // HEARTBEAT
    k(
        &[
            lo(0, 100, 0.9, 52.0, 45.0, Decay),
            lo(170, 110, 0.7, 50.0, 42.0, Decay),
        ],
        Tier::T2,
    ),
    // SPLASH
    k(
        &[
            lo(0, 250, 0.8, 58.0, 45.0, Decay),
            hi(0, 280, 0.4, 215.0, 260.0, Am(30.0)),
        ],
        Tier::T1,
    ),
    // RUMBLE_DEEP
    k(&[lo(0, 1600, 0.9, 42.0, 36.0, Am(70.0))], Tier::T3),
    // SHIMMER
    k(&[hi(0, 320, 0.5, 240.0, 260.0, Am(45.0))], Tier::T2),
    // CRACK
    k(
        &[
            hi(0, 60, 1.0, 360.0, 300.0, Decay),
            lo(0, 100, 0.7, 60.0, 50.0, Decay),
            lo(110, 180, 0.3, 80.0, 80.0, Am(30.0)),
        ],
        Tier::T3,
    ),
    // COLLAPSE
    k(&[lo(0, 1800, 1.0, 36.0, 34.0, Am(380.0))], Tier::T3),
    // BUZZ
    k(&[hi(0, 1200, 0.55, 330.0, 330.0, Am(25.0))], Tier::T2),
    // LAND_SOFT
    k(
        &[
            lo(0, 130, 0.9, 55.0, 45.0, Decay),
            hi(0, 110, 0.4, 205.0, 205.0, Am(22.0)),
        ],
        Tier::T2,
    ),
];

pub fn kind_duration_ms(kind: usize) -> u32 {
    KINDS[kind]
        .segs
        .iter()
        .map(|s| s.t as u32 + s.d as u32)
        .max()
        .unwrap_or(0)
}

/// Sample of one kind at `t` ms: (low amp, low freq, high amp, high freq). Amp is not yet multiplied by strength.
pub fn eval(kind: usize, t: f32) -> (f32, f32, f32, f32) {
    let mut r = (0.0, 0.0, 0.0, 0.0);
    for s in KINDS[kind].segs {
        let x = (t - s.t as f32) / s.d as f32;
        if !(0.0..1.0).contains(&x) {
            continue;
        }
        let bell = (std::f32::consts::PI * x).sin();
        let e = match s.env {
            Decay => (1.0 - x) * (1.0 - x),
            Rise => x,
            Bell => bell,
            Am(p) => bell * (0.65 + 0.35 * (std::f32::consts::TAU * (t - s.t as f32) / p).sin()),
        };
        let a = s.a * e;
        let f = s.f0 + (s.f1 - s.f0) * x;
        let slot = if s.hi {
            (&mut r.2, &mut r.3)
        } else {
            (&mut r.0, &mut r.1)
        };
        if a > *slot.0 {
            *slot.0 = a;
            *slot.1 = f;
        }
    }
    r
}

pub const LOOP_WIND: u32 = 0;
pub const LOOP_RAIN: u32 = 1;
pub const LOOP_WATER_PRESSURE: u32 = 2;
pub const LOOP_ENGINE: u32 = 3;
pub const LOOP_HEARTBEAT: u32 = 4;
pub const LOOP_TENSION: u32 = 5;
pub const LOOP_COUNT: usize = 6;

pub fn loop_tier(loop_kind: usize) -> Tier {
    match loop_kind as u32 {
        LOOP_WIND | LOOP_RAIN | LOOP_WATER_PRESSURE => Tier::T1,
        LOOP_ENGINE | LOOP_HEARTBEAT | LOOP_TENSION => Tier::T2,
        _ => Tier::T1,
    }
}

/// Continuous layer sample at `level` (0..1), time `now_ms`. Amp is already multiplied by level.
pub fn loop_wave(kind: usize, level: f32, now_ms: u32) -> (f32, f32, f32, f32) {
    let t = (now_ms % 100_000) as f32;
    let sin = |p: f32| 0.5 + 0.5 * (std::f32::consts::TAU * t / p).sin();
    match kind {
        0 => (0.25 * level * (0.5 + 0.5 * sin(2300.0)), 70.0, 0.0, 0.0),
        1 => (0.0, 0.0, 0.18 * level, 220.0),
        2 => (0.30 * level, 50.0, 0.0, 0.0),
        3 => (
            0.30 * level * (0.6 + 0.4 * sin(120.0 - 70.0 * level)),
            60.0,
            0.0,
            0.0,
        ),
        4 => {
            let period = 1000.0 - 600.0 * level;
            let p = t % period;
            let a = if p < 70.0 || (170.0..240.0).contains(&p) {
                0.8 * level
            } else {
                0.0
            };
            (a, 55.0, 0.0, 0.0)
        }
        5 => (
            0.35 * level,
            90.0,
            0.10 * level * (0.7 + 0.3 * sin(180.0)),
            200.0,
        ),
        _ => (0.0, 0.0, 0.0, 0.0),
    }
}

pub const KIND_NAMES: [&str; FX_KIND_COUNT] = [
    "THUD",
    "TAP",
    "DOUBLE_TAP",
    "HIT_TAKEN",
    "HIT_DEALT",
    "SWEEP",
    "SLAM",
    "LAND",
    "STEP_LIGHT",
    "STEP_HEAVY",
    "GRIT",
    "CHAIN_PULL",
    "SNAP",
    "DRY",
    "PICKUP",
    "FANFARE",
    "HEAL",
    "HEARTBEAT",
    "SPLASH",
    "RUMBLE_DEEP",
    "SHIMMER",
    "CRACK",
    "COLLAPSE",
    "BUZZ",
    "LAND_SOFT",
];
pub const LOOP_NAMES: [&str; LOOP_COUNT] = [
    "WIND",
    "RAIN",
    "WATER_PRESSURE",
    "ENGINE",
    "HEARTBEAT",
    "TENSION",
];
