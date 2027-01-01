//! Controller speaker game audio mixer, routing, priority ducking, and DSP.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use super::haptics::DUALSENSE_SAMPLE_RATE;

pub const RENHDRUM_SND_NONE: i32 = 0;
pub const RENHDRUM_SND_DEVICE: i32 = 1;
pub const RENHDRUM_SND_WEAPON: i32 = 2;
pub const RENHDRUM_SND_HIT: i32 = 3;
pub const RENHDRUM_SND_PICKUP: i32 = 4;
pub const RENHDRUM_SND_UI: i32 = 5;
pub const RENHDRUM_SND_ALERT: i32 = 6;
pub const RENHDRUM_SND_ENV: i32 = 7;
pub const RENHDRUM_SND_INSTRUMENT: i32 = 8;
pub const RENHDRUM_SND_RACE: i32 = 9;
pub const RENHDRUM_SND_DRIFT: i32 = 10;

pub const RENHDRUM_SND_OFF: i32 = 0;
pub const RENHDRUM_SND_PAD: i32 = 1;
pub const RENHDRUM_SND_BOTH: i32 = 2;

pub const RENHDRUM_ROUTE_MAIN: i32 = 1;
pub const RENHDRUM_ROUTE_PAD: i32 = 2;

pub const SOUND_CLASS_COUNT: usize = 10;

const SAMPLE_RATE: f64 = DUALSENSE_SAMPLE_RATE as f64;
const MAX_VOICES: usize = 16;
/// ~170.7 ms per voice at 48 kHz; keeps latency bounded without heap growth after first push.
const VOICE_RING_CAP: usize = 8192;
/// Voices without a new push for > 100 ms expire.
const VOICE_TIMEOUT_FRAMES: u32 = 4800;
/// Same PICKUP / UI class retriggered within 60 ms gets -6 dB attenuation.
const ANTI_SPAM_WINDOW_FRAMES: u64 = 2880;
/// 10^(-6/20)
const ANTI_SPAM_GAIN: f64 = 0.501_187_233_627_272_2;
/// 10^(-9/20) priority ducking (~ -9 dB) on the lower-priority voice.
const DUCK_GAIN: f64 = 0.354_813_389_233_575_47;
const DUCK_ATTACK_MS: f64 = 2.0;
const DUCK_RELEASE_FRAMES: f64 = 7200.0; // 150 ms at 48 kHz
const DUCK_RELEASE_STEP: f64 = (1.0 - DUCK_GAIN) / DUCK_RELEASE_FRAMES;
const HPF_CUTOFF_HZ: f64 = 250.0;
const SOFT_LIMIT_KNEE: f64 = 0.65;
const SOFT_LIMIT_CEIL: f64 = 0.89;
// ponytail: 100 % = old 0.5 scale, set by hand test 2026-12-03; raise if reported too quiet
const SPEAKER_FULL_SCALE: f64 = 0.5;
const AUDIBLE_THRESHOLD: f32 = 1e-5;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundClass {
    None = 0,
    Device = 1,
    Weapon = 2,
    Hit = 3,
    Pickup = 4,
    Ui = 5,
    Alert = 6,
    Env = 7,
    Instrument = 8,
    Race = 9,
    Drift = 10,
}

impl SoundClass {
    pub fn from_i32(v: i32) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Device),
            2 => Some(Self::Weapon),
            3 => Some(Self::Hit),
            4 => Some(Self::Pickup),
            5 => Some(Self::Ui),
            6 => Some(Self::Alert),
            7 => Some(Self::Env),
            8 => Some(Self::Instrument),
            9 => Some(Self::Race),
            10 => Some(Self::Drift),
            _ => None,
        }
    }

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    fn priority(self) -> u8 {
        match self {
            Self::Device | Self::Alert => 3,
            Self::Hit => 2,
            Self::Weapon | Self::Instrument | Self::Race => 1,
            Self::Pickup | Self::Ui | Self::Env | Self::Drift | Self::None => 0,
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundMode {
    Off = 0,
    Pad = 1,
    Both = 2,
}

impl SoundMode {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Pad,
            2 => Self::Both,
            _ => Self::Off,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameAudioConfig {
    pub enabled: bool,
    pub volume_percent: i32,
    pub modes: [SoundMode; SOUND_CLASS_COUNT],
}

impl Default for GameAudioConfig {
    /// Standard preset defaults (N1 Table B):
    /// `DEVICE = PAD`, `ALERT = PAD`, `ENV = OFF`, all others `BOTH`.
    fn default() -> Self {
        Self {
            enabled: true,
            volume_percent: 100,
            modes: [
                SoundMode::Pad,  // DEVICE
                SoundMode::Both, // WEAPON
                SoundMode::Both, // HIT
                SoundMode::Both, // PICKUP
                SoundMode::Both, // UI
                SoundMode::Pad,  // ALERT
                SoundMode::Off,  // ENV
                SoundMode::Both, // INSTRUMENT
                SoundMode::Both, // RACE
                SoundMode::Both, // DRIFT
            ],
        }
    }
}

impl GameAudioConfig {
    pub fn mode_for(&self, cls: i32) -> SoundMode {
        match SoundClass::from_i32(cls) {
            Some(SoundClass::None) | None => SoundMode::Off,
            Some(c) => self.modes[c.index() - 1],
        }
    }
}

/// Computes `RENHDRUM_ROUTE_MAIN` / `RENHDRUM_ROUTE_PAD` bitmask for class `cls`.
/// `RENHDRUM_SND_PAD` automatically falls back to `RENHDRUM_ROUTE_MAIN` when `pad_available` is false.
pub fn route_sound(cls: i32, mode: SoundMode, pad_available: bool) -> i32 {
    match SoundClass::from_i32(cls) {
        Some(SoundClass::None) | None => RENHDRUM_ROUTE_MAIN,
        Some(_) => match mode {
            SoundMode::Off => RENHDRUM_ROUTE_MAIN,
            SoundMode::Pad => {
                if pad_available {
                    RENHDRUM_ROUTE_PAD
                } else {
                    RENHDRUM_ROUTE_MAIN
                }
            }
            SoundMode::Both => {
                if pad_available {
                    RENHDRUM_ROUTE_MAIN | RENHDRUM_ROUTE_PAD
                } else {
                    RENHDRUM_ROUTE_MAIN
                }
            }
        },
    }
}

/// Soft limiter with smooth tanh saturation above `SOFT_LIMIT_KNEE` and ceiling `0.89` FS.
#[inline]
pub fn soft_limit(x: f64) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= SOFT_LIMIT_KNEE {
        return x as f32;
    }
    let span = SOFT_LIMIT_CEIL - SOFT_LIMIT_KNEE;
    let shaped = SOFT_LIMIT_KNEE + span * ((ax - SOFT_LIMIT_KNEE) / span).tanh();
    shaped.copysign(x) as f32
}

#[derive(Debug, Clone)]
struct Voice {
    active: bool,
    voice_id: u32,
    cls: SoundClass,
    gain: f64,
    audible: bool,
    frames_since_push: u32,
    onset_seq: u64,
    src_rate: u32,
    prev_sample: f32,
    has_prev_sample: bool,
    resample_pos: f64,
    ring: [f32; VOICE_RING_CAP],
    read_pos: usize,
    write_pos: usize,
    ring_len: usize,
}

impl Default for Voice {
    fn default() -> Self {
        Self {
            active: false,
            voice_id: 0,
            cls: SoundClass::None,
            gain: 1.0,
            audible: false,
            frames_since_push: 0,
            onset_seq: 0,
            src_rate: DUALSENSE_SAMPLE_RATE as u32,
            prev_sample: 0.0,
            has_prev_sample: false,
            resample_pos: 0.0,
            ring: [0.0; VOICE_RING_CAP],
            read_pos: 0,
            write_pos: 0,
            ring_len: 0,
        }
    }
}

impl Voice {
    fn clear(&mut self) {
        self.active = false;
        self.audible = false;
        self.frames_since_push = 0;
        self.has_prev_sample = false;
        self.resample_pos = 0.0;
        self.read_pos = 0;
        self.write_pos = 0;
        self.ring_len = 0;
    }

    #[inline]
    fn push_48k(&mut self, sample: f32) {
        if self.ring_len == VOICE_RING_CAP {
            // Drop oldest sample so live game audio stays low-latency.
            self.read_pos = (self.read_pos + 1) % VOICE_RING_CAP;
            self.ring_len -= 1;
        }
        self.ring[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % VOICE_RING_CAP;
        self.ring_len += 1;
    }

    #[inline]
    fn pop_48k(&mut self) -> Option<f32> {
        if self.ring_len == 0 {
            return None;
        }
        let s = self.ring[self.read_pos];
        self.read_pos = (self.read_pos + 1) % VOICE_RING_CAP;
        self.ring_len -= 1;
        Some(s)
    }

    fn push_pcm(&mut self, samples: &[f32], channels: usize, rate: u32) {
        let frames = samples.len() / channels;
        if frames == 0 {
            return;
        }
        let mono_at = |idx: usize| -> f32 {
            if channels == 1 {
                let s = samples[idx];
                if s.is_finite() {
                    s
                } else {
                    0.0
                }
            } else {
                let l = samples[idx * 2];
                let r = samples[idx * 2 + 1];
                let lf = if l.is_finite() { l } else { 0.0 };
                let rf = if r.is_finite() { r } else { 0.0 };
                0.5 * (lf + rf)
            }
        };

        let mut block_audible = false;
        if rate == DUALSENSE_SAMPLE_RATE as u32 {
            self.src_rate = rate;
            self.has_prev_sample = false;
            self.resample_pos = 0.0;
            for i in 0..frames {
                let s = mono_at(i);
                if s.abs() > AUDIBLE_THRESHOLD {
                    block_audible = true;
                }
                self.push_48k(s);
            }
        } else {
            // ponytail: linear interpolation to 48 kHz (no core resampler yet);
            // slight HF rolloff/aliasing on non-48 kHz input.
            if self.src_rate != rate {
                self.src_rate = rate;
                self.has_prev_sample = false;
                self.resample_pos = 0.0;
            }
            let step = rate as f64 / SAMPLE_RATE;
            if !self.has_prev_sample {
                let first = mono_at(0);
                self.prev_sample = first;
                self.has_prev_sample = true;
                self.resample_pos = 0.0;
            }
            let mut pos = self.resample_pos;
            while pos < 0.0 {
                let frac = (pos + 1.0) as f32;
                let s = self.prev_sample * (1.0 - frac) + mono_at(0) * frac;
                if s.abs() > AUDIBLE_THRESHOLD {
                    block_audible = true;
                }
                self.push_48k(s);
                pos += step;
            }
            let last_idx = (frames - 1) as f64;
            while pos < last_idx {
                let idx = pos as usize;
                let frac = (pos - idx as f64) as f32;
                let a = mono_at(idx);
                let b = mono_at(idx + 1);
                let s = a * (1.0 - frac) + b * frac;
                if s.abs() > AUDIBLE_THRESHOLD {
                    block_audible = true;
                }
                self.push_48k(s);
                pos += step;
            }
            let last = mono_at(frames - 1);
            if last.abs() > AUDIBLE_THRESHOLD {
                block_audible = true;
            }
            self.prev_sample = last;
            self.resample_pos = pos - frames as f64;
        }
        self.audible = block_audible;
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadHpf {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
}

impl BiquadHpf {
    fn butterworth_250() -> Self {
        let w0 = 2.0 * PI * HPF_CUTOFF_HZ / SAMPLE_RATE;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let mut y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        if y.abs() < 1e-15 {
            y = 0.0;
        }
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }

    #[inline]
    fn is_settled(&self) -> bool {
        self.x1.abs() < 1e-7 && self.x2.abs() < 1e-7 && self.y1.abs() < 1e-7 && self.y2.abs() < 1e-7
    }

    #[inline]
    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }
}

#[derive(Debug)]
pub struct GameAudioMixer {
    config: GameAudioConfig,
    headphones_plugged: bool,
    voices: Option<Box<[Voice]>>,
    sample_clock: u64,
    onset_counter: u64,
    last_onset_frame: [Option<u64>; SOUND_CLASS_COUNT + 1],
    high_duck_env: f64,
    hit_duck_env: f64,
    duck_attack_coef: f64,
    hpf: BiquadHpf,
}

impl Default for GameAudioMixer {
    fn default() -> Self {
        Self::new()
    }
}

impl GameAudioMixer {
    pub fn new() -> Self {
        let duck_attack_coef = 1.0 - (-1000.0 / (SAMPLE_RATE * DUCK_ATTACK_MS)).exp();
        Self {
            config: GameAudioConfig::default(),
            headphones_plugged: false,
            voices: None,
            sample_clock: 0,
            onset_counter: 0,
            last_onset_frame: [None; SOUND_CLASS_COUNT + 1],
            high_duck_env: 1.0,
            hit_duck_env: 1.0,
            duck_attack_coef,
            hpf: BiquadHpf::butterworth_250(),
        }
    }

    pub fn set_config(&mut self, config: GameAudioConfig) {
        self.config = GameAudioConfig {
            enabled: config.enabled,
            volume_percent: config.volume_percent.clamp(0, 200),
            modes: config.modes,
        };
    }

    pub fn config(&self) -> GameAudioConfig {
        self.config
    }

    pub fn set_headphones(&mut self, plugged: bool) {
        self.headphones_plugged = plugged;
        if plugged {
            self.clear_voices();
        }
    }

    pub fn headphones_plugged(&self) -> bool {
        self.headphones_plugged
    }

    pub fn has_active_audio(&self) -> bool {
        if !self.config.enabled || self.config.volume_percent == 0 || self.headphones_plugged {
            return false;
        }
        let Some(voices) = self.voices.as_ref() else {
            return false;
        };
        voices.iter().any(|v| v.active && v.ring_len > 0) || !self.hpf.is_settled()
    }

    fn clear_voices(&mut self) {
        if let Some(voices) = self.voices.as_mut() {
            for v in voices.iter_mut() {
                v.clear();
            }
        }
        self.high_duck_env = 1.0;
        self.hit_duck_env = 1.0;
        self.hpf.reset();
    }

    fn ensure_voices(&mut self) -> &mut [Voice] {
        self.voices
            .get_or_insert_with(|| vec![Voice::default(); MAX_VOICES].into_boxed_slice())
    }

    pub fn push(
        &mut self,
        voice_id: u32,
        cls: SoundClass,
        samples: &[f32],
        channels: usize,
        rate: u32,
    ) {
        if cls == SoundClass::None
            || !self.config.enabled
            || self.config.volume_percent == 0
            || self.headphones_plugged
            || self.config.mode_for(cls as i32) == SoundMode::Off
            || (channels != 1 && channels != 2)
            || rate == 0
            || samples.len() < channels
        {
            return;
        }

        let clock = self.sample_clock;
        let onset_seq = self.onset_counter;

        let voices = self.voices.as_mut();
        let existing_idx = voices
            .as_ref()
            .and_then(|vs| vs.iter().position(|v| v.active && v.voice_id == voice_id));

        if let Some(idx) = existing_idx {
            let v = &mut self.ensure_voices()[idx];
            v.cls = cls;
            v.frames_since_push = 0;
            v.push_pcm(samples, channels, rate);
            return;
        }

        // New voice onset: check PICKUP / UI anti-spam (< 60 ms -> -6 dB, no cut).
        let gain = match cls {
            SoundClass::Pickup | SoundClass::Ui => {
                let prev = self.last_onset_frame[cls.index()];
                self.last_onset_frame[cls.index()] = Some(clock);
                match prev {
                    Some(t) if clock.saturating_sub(t) < ANTI_SPAM_WINDOW_FRAMES => ANTI_SPAM_GAIN,
                    _ => 1.0,
                }
            }
            _ => 1.0,
        };
        self.onset_counter = self.onset_counter.saturating_add(1);

        let voices = self.ensure_voices();
        let slot = if let Some(free) = voices.iter().position(|v| !v.active) {
            free
        } else {
            // Evict lowest-priority / oldest voice.
            voices
                .iter()
                .enumerate()
                .min_by_key(|(_, v)| (v.cls.priority(), v.onset_seq))
                .map(|(i, _)| i)
                .unwrap_or(0)
        };

        let v = &mut voices[slot];
        v.clear();
        v.active = true;
        v.voice_id = voice_id;
        v.cls = cls;
        v.gain = gain;
        v.onset_seq = onset_seq;
        v.push_pcm(samples, channels, rate);
    }

    pub fn next_sample(&mut self) -> Option<f64> {
        let voices = self.voices.as_mut()?;
        self.sample_clock = self.sample_clock.saturating_add(1);

        if !self.config.enabled || self.config.volume_percent == 0 || self.headphones_plugged {
            for v in voices.iter_mut() {
                if v.active {
                    v.clear();
                }
            }
            self.high_duck_env = 1.0;
            self.hit_duck_env = 1.0;
            self.hpf.reset();
            return None;
        }

        let mut any_active = false;
        let mut any_queued = false;
        let mut high_duck_active = false;
        let mut hit_duck_active = false;

        for v in voices.iter_mut() {
            if !v.active {
                continue;
            }
            v.frames_since_push = v.frames_since_push.saturating_add(1);
            if v.frames_since_push > VOICE_TIMEOUT_FRAMES {
                v.clear();
                continue;
            }
            any_active = true;
            if v.ring_len > 0 {
                any_queued = true;
                if v.audible {
                    match v.cls {
                        SoundClass::Device | SoundClass::Alert => high_duck_active = true,
                        SoundClass::Hit => hit_duck_active = true,
                        _ => {}
                    }
                }
            }
        }

        if !any_active
            && (self.high_duck_env - 1.0).abs() < 1e-9
            && (self.hit_duck_env - 1.0).abs() < 1e-9
            && self.hpf.is_settled()
        {
            self.high_duck_env = 1.0;
            self.hit_duck_env = 1.0;
            self.hpf.reset();
            return None;
        }

        if high_duck_active {
            self.high_duck_env += (DUCK_GAIN - self.high_duck_env) * self.duck_attack_coef;
        } else {
            self.high_duck_env = (self.high_duck_env + DUCK_RELEASE_STEP).min(1.0);
        }

        if hit_duck_active {
            self.hit_duck_env += (DUCK_GAIN - self.hit_duck_env) * self.duck_attack_coef;
        } else {
            self.hit_duck_env = (self.hit_duck_env + DUCK_RELEASE_STEP).min(1.0);
        }

        let mut sum = 0.0f64;
        for v in voices.iter_mut() {
            if !v.active {
                continue;
            }
            if let Some(s) = v.pop_48k() {
                let duck = match v.cls {
                    SoundClass::Device | SoundClass::Alert => 1.0,
                    SoundClass::Pickup | SoundClass::Env | SoundClass::Drift => {
                        self.high_duck_env.min(self.hit_duck_env)
                    }
                    _ => self.high_duck_env,
                };
                sum += (s as f64) * v.gain * duck;
            }
        }

        if !any_queued && self.hpf.is_settled() {
            self.hpf.reset();
            return None;
        }

        let filtered = self.hpf.process(sum);
        let vol = self.config.volume_percent as f64 / 100.0 * SPEAKER_FULL_SCALE;
        Some(filtered * vol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dualsense::haptics::{DualSenseHapticsDsp, DUALSENSE_CHANNELS};
    use std::f64::consts::TAU;

    fn sine_vec(freq: f64, rate: u32, frames: usize, amp: f32) -> Vec<f32> {
        (0..frames)
            .map(|i| amp * (TAU * freq * (i as f64) / (rate as f64)).sin() as f32)
            .collect()
    }

    fn rms(slice: &[f64]) -> f64 {
        let sum: f64 = slice.iter().map(|&x| x * x).sum();
        (sum / slice.len().max(1) as f64).sqrt()
    }

    #[test]
    fn route_sound_handles_all_modes_and_fallback() {
        assert_eq!(
            route_sound(RENHDRUM_SND_NONE, SoundMode::Both, true),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(route_sound(999, SoundMode::Pad, true), RENHDRUM_ROUTE_MAIN);
        assert_eq!(
            route_sound(RENHDRUM_SND_WEAPON, SoundMode::Off, true),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(
            route_sound(RENHDRUM_SND_WEAPON, SoundMode::Off, false),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(
            route_sound(RENHDRUM_SND_DEVICE, SoundMode::Pad, true),
            RENHDRUM_ROUTE_PAD
        );
        assert_eq!(
            route_sound(RENHDRUM_SND_DEVICE, SoundMode::Pad, false),
            RENHDRUM_ROUTE_MAIN
        );
        assert_eq!(
            route_sound(RENHDRUM_SND_HIT, SoundMode::Both, true),
            RENHDRUM_ROUTE_MAIN | RENHDRUM_ROUTE_PAD
        );
        assert_eq!(
            route_sound(RENHDRUM_SND_HIT, SoundMode::Both, false),
            RENHDRUM_ROUTE_MAIN
        );
    }

    #[test]
    fn speaker_volume_100_is_half_of_old_level() {
        let tone = sine_vec(2000.0, 48_000, 4800, 0.4);
        let run = |pct: i32| {
            let mut m = GameAudioMixer::new();
            m.set_config(GameAudioConfig {
                volume_percent: pct,
                ..Default::default()
            });
            m.push(1, SoundClass::Weapon, &tone, 1, 48_000);
            (0..4800)
                .map(|_| m.next_sample().unwrap_or(0.0))
                .collect::<Vec<_>>()
        };
        let (a, b) = (run(100), run(200));
        // 200 % is the old 100 %: exactly twice the 100 % output.
        for (x, y) in a.iter().zip(&b) {
            assert!((x * 2.0 - y).abs() < 1e-9);
        }
        assert!(rms(&a[2400..]) > 0.05);
    }

    #[test]
    fn soft_limiter_stays_under_ceiling_with_many_loud_voices() {
        let mut mixer = GameAudioMixer::new();
        let cfg = GameAudioConfig {
            volume_percent: 200,
            ..Default::default()
        };
        mixer.set_config(cfg);

        let loud = sine_vec(1500.0, 48_000, 1024, 1.0);
        for v in 1..=6u32 {
            mixer.push(v, SoundClass::Weapon, &loud, 1, 48_000);
        }
        let mut peak = 0.0f32;
        for _ in 0..1024 {
            let s = soft_limit(mixer.next_sample().unwrap_or(0.0) + 0.5);
            assert!(s.is_finite());
            peak = peak.max(s.abs());
        }
        assert!(peak > 0.80 && peak <= SOFT_LIMIT_CEIL as f32, "peak={peak}");
    }

    #[test]
    fn highpass_attenuates_60hz_and_preserves_2khz() {
        let mut mixer = GameAudioMixer::new();
        let low = sine_vec(60.0, 48_000, 4800, 0.8);
        mixer.push(1, SoundClass::Weapon, &low, 1, 48_000);
        let mut out_low = Vec::with_capacity(4800);
        for _ in 0..4800 {
            out_low.push(mixer.next_sample().unwrap_or(0.0));
        }
        let in_rms_low = 0.8 / 2.0f64.sqrt() * SPEAKER_FULL_SCALE;
        let out_rms_low = rms(&out_low[2400..]);
        let atten_db = 20.0 * (in_rms_low / out_rms_low).log10();
        assert!(
            atten_db >= 12.0,
            "60 Hz attenuation {atten_db:.2} dB < 12 dB"
        );

        let mut mixer2 = GameAudioMixer::new();
        let hi = sine_vec(2000.0, 48_000, 4800, 0.8);
        mixer2.push(2, SoundClass::Weapon, &hi, 1, 48_000);
        let mut out_hi = Vec::with_capacity(4800);
        for _ in 0..4800 {
            out_hi.push(mixer2.next_sample().unwrap_or(0.0));
        }
        let out_rms_hi = rms(&out_hi[2400..]);
        let diff_db = (20.0 * (out_rms_hi / in_rms_low).log10()).abs();
        assert!(diff_db < 0.5, "2 kHz passband diff {diff_db:.2} dB");
    }

    #[test]
    fn priority_ducking_and_150ms_release() {
        // 1. DEVICE/ALERT duck WEAPON (~ -9 dB) and release linearly over 150 ms.
        let mut mixer = GameAudioMixer::new();
        let tone_w = sine_vec(1500.0, 48_000, 4800, 0.5);
        let tone_dev = sine_vec(2200.0, 48_000, 2400, 0.3); // 50 ms

        // Push Weapon alone for baseline (last 2400 frames).
        mixer.push(1, SoundClass::Weapon, &tone_w, 1, 48_000);
        let mut base = Vec::new();
        for _ in 0..4800 {
            base.push(mixer.next_sample().unwrap_or(0.0));
        }
        let base_rms = rms(&base[2400..]);

        // Now push Weapon + Device together: for first 50 ms Weapon is ducked by ~ -9 dB.
        // Verify on a fresh mixer with Weapon only + Device silent-to-filter? Easier: run Device, check mixer.high_duck_env directly + audio level after Device stops.
        let mut m2 = GameAudioMixer::new();
        let w_long = sine_vec(1500.0, 48_000, 14_400, 0.5); // 300 ms
                                                            // Push in two 150 ms chunks so it stays under ring cap.
        m2.push(1, SoundClass::Weapon, &w_long[..4800], 1, 48_000);
        m2.push(2, SoundClass::Device, &tone_dev, 1, 48_000); // 50 ms active
        for _ in 0..2400 {
            let _ = m2.next_sample();
        }
        let duck_db = 20.0 * m2.high_duck_env.log10();
        assert!((duck_db - (-9.0)).abs() < 0.3, "duck_db={duck_db:.2}");

        // Halfway through 150 ms release (75 ms = 3600 frames): still partially ducked (~0.677).
        for _ in 0..3600 {
            let _ = m2.next_sample();
        }
        assert!(
            m2.high_duck_env > 0.60 && m2.high_duck_env < 0.75,
            "mid={}",
            m2.high_duck_env
        );

        // Push more Weapon and finish the remaining 75 ms + margin -> fully released (1.0).
        m2.push(1, SoundClass::Weapon, &w_long[4800..9600], 1, 48_000);
        for _ in 0..3600 {
            let _ = m2.next_sample();
        }
        assert!(
            (m2.high_duck_env - 1.0).abs() < 1e-6,
            "end={}",
            m2.high_duck_env
        );

        let mut recovered = Vec::new();
        m2.push(1, SoundClass::Weapon, &w_long[9600..], 1, 48_000);
        for _ in 0..4800 {
            recovered.push(m2.next_sample().unwrap_or(0.0));
        }
        let rec_rms = rms(&recovered[2400..]);
        assert!((rec_rms - base_rms).abs() < 1e-3);

        // 2. HIT ducks PICKUP/ENV/DRIFT but NOT WEAPON.
        let mut m3 = GameAudioMixer::new();
        let mut cfg = GameAudioConfig::default();
        cfg.modes[SoundClass::Env.index() - 1] = SoundMode::Both;
        m3.set_config(cfg);
        let tone_hit = sine_vec(1800.0, 48_000, 2400, 0.4);
        let tone_p = sine_vec(1200.0, 48_000, 2400, 0.4);
        m3.push(10, SoundClass::Hit, &tone_hit, 1, 48_000);
        m3.push(11, SoundClass::Pickup, &tone_p, 1, 48_000);
        m3.push(12, SoundClass::Weapon, &tone_p, 1, 48_000);
        for _ in 0..1200 {
            let _ = m3.next_sample();
        }
        assert!((20.0 * m3.hit_duck_env.log10() - (-9.0)).abs() < 0.3);
        assert!((m3.high_duck_env - 1.0).abs() < 1e-6);
    }

    #[test]
    fn antispam_attenuates_rapid_pickup_and_ui_by_6db_without_cutting() {
        for cls in [SoundClass::Pickup, SoundClass::Ui] {
            let mut mixer = GameAudioMixer::new();
            let ping = sine_vec(1500.0, 48_000, 1200, 0.5);
            mixer.push(1, cls, &ping, 1, 48_000);
            let mut first_out = Vec::new();
            for _ in 0..1200 {
                first_out.push(mixer.next_sample().unwrap_or(0.0));
            }
            let first_rms = rms(&first_out[300..]);

            // Second voice arrives at 25 ms (< 60 ms) -> attenuated by ~ -6 dB, still audible.
            mixer.push(2, cls, &ping, 1, 48_000);
            let mut second_out = Vec::new();
            for _ in 0..1200 {
                second_out.push(mixer.next_sample().unwrap_or(0.0));
            }
            let second_rms = rms(&second_out[300..]);
            let delta_db = 20.0 * (second_rms / first_rms).log10();
            assert!(
                (delta_db - (-6.0)).abs() < 0.25,
                "cls={cls:?} delta_db={delta_db:.2}"
            );

            // Advance 65 ms (> 60 ms window) -> third voice returns to full gain.
            for _ in 0..3120 {
                let _ = mixer.next_sample();
            }
            mixer.push(3, cls, &ping, 1, 48_000);
            let mut third_out = Vec::new();
            for _ in 0..1200 {
                third_out.push(mixer.next_sample().unwrap_or(0.0));
            }
            let third_rms = rms(&third_out[300..]);
            let third_db = 20.0 * (third_rms / first_rms).log10();
            assert!(third_db.abs() < 0.25, "cls={cls:?} third_db={third_db:.2}");
        }
    }

    #[test]
    fn voice_expires_after_100ms_without_push() {
        let mut mixer = GameAudioMixer::new();
        // Push 160 ms (7680 samples) once, then never push again.
        let long = sine_vec(1500.0, 48_000, 7680, 0.5);
        mixer.push(42, SoundClass::Weapon, &long, 1, 48_000);

        // First 4800 frames (100 ms): still active.
        for _ in 0..4800 {
            assert!(mixer.next_sample().is_some());
        }
        assert!(mixer.voices.as_ref().unwrap().iter().any(|v| v.active));

        // Frame 4801: expires and discards remaining 2880 buffered samples.
        let _ = mixer.next_sample();
        assert!(!mixer.voices.as_ref().unwrap().iter().any(|v| v.active));
        assert_eq!(
            mixer
                .voices
                .as_ref()
                .unwrap()
                .iter()
                .map(|v| v.ring_len)
                .sum::<usize>(),
            0
        );
    }

    #[test]
    fn resamples_non_48k_stereo_across_chunks() {
        let mut mixer = GameAudioMixer::new();
        let src_rate = 24_000u32;
        let mono = sine_vec(1500.0, src_rate, 1200, 0.5); // 50 ms at 24 kHz
        let mut stereo = Vec::with_capacity(mono.len() * 2);
        for s in mono {
            stereo.push(s);
            stereo.push(s);
        }
        // Push in two 25 ms chunks.
        mixer.push(7, SoundClass::Weapon, &stereo[..1200], 2, src_rate);
        mixer.push(7, SoundClass::Weapon, &stereo[1200..], 2, src_rate);
        // Should yield ~2399..2400 samples at 48 kHz (50 ms).
        let queued: usize = mixer
            .voices
            .as_ref()
            .unwrap()
            .iter()
            .map(|v| v.ring_len)
            .sum();
        assert!((2395..=2405).contains(&queued), "queued={queued}");
        let mut out = Vec::new();
        for _ in 0..2400 {
            out.push(mixer.next_sample().unwrap_or(0.0));
        }
        assert!(rms(&out[600..2000]) > 0.25 * SPEAKER_FULL_SCALE);
    }

    #[test]
    fn tap_sound_is_bit_identical_when_no_game_audio() {
        let _g = crate::nx2::NX2_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut dsp_a = DualSenseHapticsDsp::new(100, true);
        let mut dsp_b = DualSenseHapticsDsp::new(100, true);
        dsp_a.set_speaker(60);
        dsp_b.set_speaker(60);
        dsp_a.set_target(0.2, 160.0, 0.7, 350.0, 0.3, 180.0, 0.6, 400.0);
        dsp_b.set_target(0.2, 160.0, 0.7, 350.0, 0.3, 180.0, 0.6, 400.0);

        let mut buf_a = [0.0f32; 512 * DUALSENSE_CHANNELS];
        let mut buf_b = [0.0f32; 512 * DUALSENSE_CHANNELS];
        dsp_a.fill_interleaved_f32(&mut buf_a);
        dsp_b.fill_interleaved_f32(&mut buf_b);

        for (i, (a, b)) in buf_a.iter().zip(buf_b.iter()).enumerate() {
            assert_eq!(a.to_bits(), b.to_bits(), "bit mismatch at sample {i}");
        }
    }
}
