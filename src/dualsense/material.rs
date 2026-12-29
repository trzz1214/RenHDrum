//! Recorded CC0 material sounds for the DualSense speaker (metal, wood, stone, sand, gravel, grass, snow, water).
//! One voice per controller; each material cycles through its takes at a slight random pitch shift. No allocation.
//! See `NOTICE` for sources and license.

use super::haptics::DUALSENSE_SAMPLE_RATE;
use super::material_clips::{CLIPS, CLIP_RATE};
use super::rng::xorshift_unit;

pub const RENHDRUM_MATERIAL_COUNT: i32 = 8;

const FS: f64 = DUALSENSE_SAMPLE_RATE as f64;
const STEP_BASE: f64 = CLIP_RATE / FS;
const PITCH_JITTER: f64 = 0.03;
const FADE_SAMPLES: u32 = (FS * 0.005) as u32;
const SEED: u32 = 0x51A7_E21D;

static PCM: &[u8] = include_bytes!("material_sounds.bin");

#[inline]
fn read_sample(start: u32, len: u32, idx: isize) -> f64 {
    let i = idx.clamp(0, len as isize - 1) as usize;
    let off = (start as usize + i) * 2;
    i16::from_le_bytes([PCM[off], PCM[off + 1]]) as f64 / 32768.0
}

/// 4-point Catmull-Rom cubic interpolation at fractional offset `t` in `[0, 1)`.
#[inline]
fn cubic(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let a = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
    let b = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c = -0.5 * y0 + 0.5 * y2;
    ((a * t + b) * t + c) * t + y1
}

#[derive(Clone, Copy)]
struct ClipPlayer {
    start: u32,
    len: u32,
    pos: f64,
    step: f64,
    level: f64,
}

impl ClipPlayer {
    const fn empty() -> Self {
        Self {
            start: 0,
            len: 0,
            pos: 0.0,
            step: 0.0,
            level: 0.0,
        }
    }

    #[inline]
    fn active(&self) -> bool {
        self.len > 0 && self.pos < self.len as f64
    }

    #[inline]
    fn next_sample(&mut self) -> f64 {
        let i = self.pos as isize;
        let t = self.pos - i as f64;
        let s = cubic(
            read_sample(self.start, self.len, i - 1),
            read_sample(self.start, self.len, i),
            read_sample(self.start, self.len, i + 1),
            read_sample(self.start, self.len, i + 2),
            t,
        );
        self.pos += self.step;
        s * self.level
    }
}

#[derive(Clone, Copy)]
pub(super) struct MaterialVoice {
    cur: ClipPlayer,
    old: ClipPlayer,
    fade_left: u32,
    next: [u8; RENHDRUM_MATERIAL_COUNT as usize],
    rng: u32,
}

impl MaterialVoice {
    pub(super) fn new() -> Self {
        Self {
            cur: ClipPlayer::empty(),
            old: ClipPlayer::empty(),
            fade_left: 0,
            next: [0; RENHDRUM_MATERIAL_COUNT as usize],
            rng: SEED,
        }
    }

    #[inline]
    pub(super) fn active(&self) -> bool {
        self.cur.active() || self.fade_left > 0
    }

    /// Stops any playing or fading take while keeping the per-material take counter and RNG state.
    pub(super) fn stop(&mut self) {
        self.cur = ClipPlayer::empty();
        self.old = ClipPlayer::empty();
        self.fade_left = 0;
    }

    /// `material` must be in `0..RENHDRUM_MATERIAL_COUNT`, `level` in `0..=1`.
    pub(super) fn play(&mut self, material: usize, level: f32) {
        if self.cur.active() {
            self.old = self.cur;
            self.fade_left = FADE_SAMPLES;
        }
        let takes = CLIPS[material];
        let idx = self.next[material] as usize % takes.len();
        self.next[material] = ((idx + 1) % takes.len()) as u8;
        let (start, len) = takes[idx];
        let pitch = 1.0 + xorshift_unit(&mut self.rng) as f64 * PITCH_JITTER;
        self.cur = ClipPlayer {
            start,
            len,
            pos: 0.0,
            step: STEP_BASE * pitch,
            level: level as f64,
        };
    }

    #[inline]
    pub(super) fn next_sample(&mut self) -> f64 {
        let mut out = 0.0;
        if self.cur.active() {
            out += self.cur.next_sample();
        }
        if self.fade_left > 0 {
            if self.old.active() {
                let gain = self.fade_left as f64 / FADE_SAMPLES as f64;
                out += self.old.next_sample() * gain;
                self.fade_left -= 1;
            } else {
                self.fade_left = 0;
            }
        }
        out.clamp(-1.0, 1.0)
    }
}
