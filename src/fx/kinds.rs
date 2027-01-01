//! Effect kind table: 40 one-shot kinds + 9 continuous layers.

#[derive(Clone, Copy)]
pub enum Env {
    Decay,
    Linear,
    Rise,
    Bell,
    /// Bell times a sine amplitude modulation with period `ms`.
    Am(f32),
    /// Linear decay times a sine amplitude modulation with period `ms`.
    DecayAm(f32),
    /// Holds level.
    Hold,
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
pub const FX_STEP_GRASS: u32 = 25;
pub const FX_STEP_SAND: u32 = 26;
pub const FX_STEP_WATER: u32 = 27;
pub const FX_STEP_METAL: u32 = 28;
pub const FX_STEP_WOOD: u32 = 29;
pub const FX_STEP_ICE: u32 = 30;
pub const FX_STEP_SNOW: u32 = 31;
pub const FX_STEP_MUD: u32 = 32;
pub const FX_STEP_STONE: u32 = 33;
pub const FX_IMP_LIGHT_TAP: u32 = 34;
pub const FX_MOMENT_CHARGE: u32 = 35;
pub const FX_MOMENT_SPLASH: u32 = 36;
pub const FX_MOMENT_CLOTH: u32 = 37;
pub const FX_MOMENT_BLAST: u32 = 38;
pub const FX_MOMENT_FIRE: u32 = 39;
pub const FX_KIND_COUNT: usize = 40;
/// Bit flag ORed into `kind` to play a one-shot at true strength (skips front attenuation).
pub const FX_MOMENT: u32 = 0x100;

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
    // STEP_GRASS (25)
    k(&[hi(0, 120, 0.35, 215.0, 245.0, Am(12.0))], Tier::T1),
    // STEP_SAND (26)
    k(
        &[
            hi(0, 140, 0.40, 180.0, 210.0, Am(20.0)),
            lo(0, 90, 0.15, 90.0, 85.0, Decay),
        ],
        Tier::T1,
    ),
    // STEP_WATER (27)
    k(
        &[
            lo(0, 200, 0.45, 70.0, 62.0, Bell),
            hi(60, 80, 0.25, 155.0, 150.0, Decay),
        ],
        Tier::T1,
    ),
    // STEP_METAL (28)
    k(
        &[
            hi(0, 180, 0.50, 150.0, 140.0, Decay),
            hi(0, 35, 0.55, 320.0, 320.0, Decay),
        ],
        Tier::T1,
    ),
    // STEP_WOOD (29)
    k(
        &[
            lo(0, 140, 0.60, 86.0, 80.0, Decay),
            hi(0, 25, 0.45, 140.0, 140.0, Decay),
        ],
        Tier::T1,
    ),
    // STEP_ICE (30)
    k(
        &[
            hi(0, 60, 0.40, 180.0, 170.0, Decay),
            hi(20, 40, 0.25, 480.0, 480.0, Decay),
        ],
        Tier::T1,
    ),
    // STEP_SNOW (31)
    k(
        &[
            lo(0, 90, 0.50, 62.0, 58.0, Am(18.0)),
            hi(0, 30, 0.25, 300.0, 300.0, Decay),
        ],
        Tier::T1,
    ),
    // STEP_MUD (32)
    k(&[lo(0, 220, 0.55, 52.0, 48.0, Bell)], Tier::T1),
    // STEP_STONE (33)
    k(
        &[
            hi(0, 70, 0.50, 147.0, 140.0, Decay),
            lo(0, 60, 0.40, 70.0, 60.0, Decay),
        ],
        Tier::T1,
    ),
    // IMP_LIGHT_TAP (34)
    k(&[lo(0, 100, 0.45, 97.7, 97.7, Decay)], Tier::T2),
    // MOMENT_CHARGE (35): light start, swells to a peak around 350 ms, ends before the sound fades.
    kx(
        &[
            hi(0, 20, 0.005, 260.0, 260.0, Hold),
            lo(0, 20, 0.005, 160.0, 160.0, Hold),
            hi(20, 20, 0.018, 260.0, 260.0, Hold),
            lo(20, 20, 0.018, 160.0, 160.0, Hold),
            hi(40, 20, 0.027, 260.0, 260.0, Hold),
            lo(40, 20, 0.027, 160.0, 160.0, Hold),
            hi(60, 20, 0.043, 260.0, 260.0, Hold),
            lo(60, 20, 0.043, 160.0, 160.0, Hold),
            hi(80, 20, 0.088, 260.0, 260.0, Hold),
            lo(80, 20, 0.088, 160.0, 160.0, Hold),
            hi(100, 20, 0.13, 260.0, 260.0, Hold),
            lo(100, 20, 0.13, 160.0, 160.0, Hold),
            hi(120, 20, 0.126, 260.0, 260.0, Hold),
            lo(120, 20, 0.126, 160.0, 160.0, Hold),
            hi(140, 20, 0.188, 260.0, 260.0, Hold),
            lo(140, 20, 0.188, 160.0, 160.0, Hold),
            hi(160, 20, 0.166, 260.0, 260.0, Hold),
            lo(160, 20, 0.166, 160.0, 160.0, Hold),
            hi(180, 20, 0.173, 260.0, 260.0, Hold),
            lo(180, 20, 0.173, 160.0, 160.0, Hold),
            hi(200, 20, 0.136, 260.0, 260.0, Hold),
            lo(200, 20, 0.136, 160.0, 160.0, Hold),
            hi(220, 20, 0.191, 260.0, 260.0, Hold),
            lo(220, 20, 0.191, 160.0, 160.0, Hold),
            hi(240, 20, 0.314, 260.0, 260.0, Hold),
            lo(240, 20, 0.314, 160.0, 160.0, Hold),
            hi(260, 20, 0.309, 260.0, 260.0, Hold),
            lo(260, 20, 0.309, 160.0, 160.0, Hold),
            hi(280, 20, 0.244, 260.0, 260.0, Hold),
            lo(280, 20, 0.244, 160.0, 160.0, Hold),
            hi(300, 20, 0.265, 260.0, 260.0, Hold),
            lo(300, 20, 0.265, 160.0, 160.0, Hold),
            hi(320, 20, 0.396, 346.0, 346.0, Hold),
            lo(320, 20, 0.396, 160.0, 160.0, Hold),
            hi(340, 20, 0.631, 346.0, 346.0, Hold),
            lo(340, 20, 0.631, 160.0, 160.0, Hold),
            hi(360, 20, 0.7, 346.0, 346.0, Hold),
            lo(360, 20, 0.7, 160.0, 160.0, Hold),
            hi(380, 20, 0.638, 346.0, 346.0, Hold),
            lo(380, 20, 0.638, 160.0, 160.0, Hold),
            hi(400, 20, 0.675, 260.0, 260.0, Hold),
            lo(400, 20, 0.675, 160.0, 160.0, Hold),
            hi(420, 20, 0.43, 260.0, 260.0, Hold),
            lo(420, 20, 0.43, 160.0, 160.0, Hold),
            hi(440, 20, 0.197, 260.0, 260.0, Hold),
            lo(440, 20, 0.197, 160.0, 160.0, Hold),
            hi(460, 20, 0.191, 260.0, 260.0, Hold),
            lo(460, 20, 0.191, 160.0, 160.0, Hold),
            hi(480, 20, 0.271, 260.0, 260.0, Hold),
            lo(480, 20, 0.271, 160.0, 160.0, Hold),
            hi(500, 20, 0.259, 260.0, 260.0, Hold),
            lo(500, 20, 0.259, 160.0, 160.0, Hold),
            hi(520, 20, 0.197, 260.0, 260.0, Hold),
            lo(520, 20, 0.197, 160.0, 160.0, Hold),
            hi(540, 20, 0.087, 260.0, 260.0, Hold),
            lo(540, 20, 0.087, 160.0, 160.0, Hold),
            hi(560, 20, 0.108, 260.0, 260.0, Hold),
            lo(560, 20, 0.108, 160.0, 160.0, Hold),
            hi(580, 20, 0.093, 260.0, 260.0, Hold),
            lo(580, 20, 0.093, 160.0, 160.0, Hold),
            hi(600, 20, 0.078, 260.0, 260.0, Hold),
            lo(600, 20, 0.078, 160.0, 160.0, Hold),
            hi(620, 20, 0.045, 346.0, 346.0, Hold),
            lo(620, 20, 0.045, 160.0, 160.0, Hold),
            hi(640, 20, 0.014, 260.0, 260.0, Hold),
            lo(640, 20, 0.014, 160.0, 160.0, Hold),
        ],
        Tier::T2,
    ),
    // MOMENT_SPLASH (36)
    kx(
        &[
            lo(0, 60, 0.22, 155.0, 120.0, Linear),
            hi(0, 60, 0.24, 250.0, 262.0, Linear),
            lo(80, 80, 0.17, 190.0, 140.0, Bell),
            hi(80, 80, 0.20, 260.0, 275.0, Bell),
            hi(160, 300, 0.08, 290.0, 300.0, Linear),
        ],
        Tier::T2,
    ),
    // MOMENT_CLOTH (37)
    kx(
        &[
            lo(0, 70, 0.32, 165.0, 120.0, Linear),
            hi(0, 50, 0.20, 300.0, 250.0, Decay),
            lo(90, 300, 0.17, 115.0, 95.0, DecayAm(70.0)),
        ],
        Tier::T2,
    ),
    // MOMENT_BLAST (38)
    kx(
        &[
            lo(0, 140, 0.72, 150.0, 80.0, Linear),
            lo(140, 760, 0.36, 88.0, 62.0, Linear),
            hi(0, 90, 0.32, 250.0, 200.0, Linear),
        ],
        Tier::T3,
    ),
    // MOMENT_FIRE (39)
    kx(
        &[
            lo(0, 130, 0.78, 140.0, 88.0, Linear),
            lo(130, 1070, 0.40, 86.0, 60.0, DecayAm(70.0)),
            hi(0, 70, 0.28, 240.0, 200.0, Linear),
        ],
        Tier::T3,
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
        let local_t = t - s.t as f32;
        let x = local_t / s.d as f32;
        if !(0.0..1.0).contains(&x) {
            continue;
        }
        let bell = (std::f32::consts::PI * x).sin();
        let e = match s.env {
            Decay => (1.0 - x) * (1.0 - x),
            Linear => 1.0 - x,
            Rise => x,
            Bell => bell,
            Am(p) => bell * (0.65 + 0.35 * (std::f32::consts::TAU * local_t / p).sin()),
            DecayAm(p) => (1.0 - x) * (0.65 + 0.35 * (std::f32::consts::TAU * local_t / p).sin()),
            Hold => 1.0,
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
pub const LOOP_ICE_SLIDE: u32 = 6;
pub const LOOP_WADE: u32 = 7;
pub const LOOP_HAIL: u32 = 8;
pub const LOOP_COUNT: usize = 9;

pub fn loop_tier(loop_kind: usize) -> Tier {
    match loop_kind as u32 {
        LOOP_WIND | LOOP_RAIN | LOOP_WATER_PRESSURE | LOOP_ICE_SLIDE | LOOP_WADE | LOOP_HAIL => {
            Tier::T1
        }
        LOOP_ENGINE | LOOP_HEARTBEAT | LOOP_TENSION => Tier::T2,
        _ => Tier::T1,
    }
}

/// splitmix64 to 0..1, so rain droplets are random yet a pure function of time.
fn unit_hash(x: u64) -> f32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Continuous layer sample at `level` (0..1), time `now_ms`. Amp is already multiplied by level.
pub fn loop_wave(kind: usize, level: f32, now_ms: u32) -> (f32, f32, f32, f32) {
    let t = (now_ms % 100_000) as f32;
    let sin = |p: f32| 0.5 + 0.5 * (std::f32::consts::TAU * t / p).sin();
    match kind {
        0 => (0.25 * level * (0.5 + 0.5 * sin(2300.0)), 70.0, 0.0, 0.0),
        1 => {
            // Rain = tiny droplets: 30 ms cells, a cell has a droplet if its hash < density, droplet lasts the first 18 ms, high band only.
            // Fixed-cell droplets; a stateful Poisson process would give a more natural density.
            let cell = (now_ms / 30) as u64;
            if level <= 0.0 || now_ms % 30 >= 18 || unit_hash(cell) >= 0.06 + 0.20 * level {
                return (0.0, 0.0, 0.0, 0.0);
            }
            let r2 = unit_hash(cell ^ 0xA5A5_5A5A_DEAD_BEEF);
            (0.0, 0.0, level * (0.12 + 0.10 * r2), 260.0 + 60.0 * r2)
        }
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
        6 => {
            if level <= 0.0 {
                return (0.0, 0.0, 0.0, 0.0);
            }
            let base = 0.20 * level * (0.7 + 0.3 * sin(90.0));
            if now_ms % 400 < 20 {
                (0.0, 0.0, (base + 0.15 * level).min(1.0), 480.0)
            } else {
                (0.0, 0.0, base, 177.0)
            }
        }
        7 => {
            if level <= 0.0 {
                return (0.0, 0.0, 0.0, 0.0);
            }
            (0.25 * level * (0.6 + 0.4 * sin(700.0)), 62.0, 0.0, 0.0)
        }
        8 => {
            // synthesized approximation: no measured hail sample exists
            if level <= 0.0 {
                return (0.0, 0.0, 0.0, 0.0);
            }
            let cell = (now_ms / 40) as u64;
            let offset = now_ms % 40;
            let density = 0.08 + 0.72 * level;
            if unit_hash(cell ^ 0x517C_C1B7_2722_0A95) >= density {
                return (0.0, 0.0, 0.0, 0.0);
            }
            let dur = 3 + (unit_hash(cell ^ 0x6C62_272E_07BB_0142) * 6.0) as u32;
            // Offset pings away from t=0 so the first cell never gets clipped during fade-in start.
            if !(10..10 + dur).contains(&offset) {
                return (0.0, 0.0, 0.0, 0.0);
            }
            let hz = 200.0 + 250.0 * unit_hash(cell ^ 0x9E37_79B9_7F4A_7C15);
            let amp = level * (0.20 + 0.25 * unit_hash(cell ^ 0xBF58_476D_1CE4_E5B9));
            (0.0, 0.0, amp, hz)
        }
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
    "STEP_GRASS",
    "STEP_SAND",
    "STEP_WATER",
    "STEP_METAL",
    "STEP_WOOD",
    "STEP_ICE",
    "STEP_SNOW",
    "STEP_MUD",
    "STEP_STONE",
    "IMP_LIGHT_TAP",
    "MOMENT_CHARGE",
    "MOMENT_SPLASH",
    "MOMENT_CLOTH",
    "MOMENT_BLAST",
    "MOMENT_FIRE",
];
pub const LOOP_NAMES: [&str; LOOP_COUNT] = [
    "WIND",
    "RAIN",
    "WATER_PRESSURE",
    "ENGINE",
    "HEARTBEAT",
    "TENSION",
    "ICE_SLIDE",
    "WADE",
    "HAIL",
];
