//! Sound-shaped haptics for DualSense.
//! Rust port of a C reference model, checked against `tests/golden/touch.csv`:
//! - `touch_look`: analyses one mono 48 kHz sound clip once when queued.
//! - `Touch`: single-channel per-sample processor (4 voices, zero runtime allocation).
//! - `TouchPair`: left/right `Touch` pair sharing four fixed 8192-sample input ring buffers.

use std::sync::LazyLock;

pub const TC_RATE: i32 = 48_000;
/// Maximum samples examined by `touch_look` (0.6 s at 48 kHz).
pub const TC_LOOK: usize = 28_800;
/// +7 dB mix boost.
pub const TC_BOOST: f32 = 2.2387;
pub const TC_NATIVE: f32 = 0.6;
pub const TC_SOUND: f32 = 0.8;
/// Long sounds: base touch weight.
pub const TC_BASE: f32 = 0.6;
/// Long sounds: grain layer weight.
pub const TC_GRAIN: f32 = 0.55;
/// Normalization `sqrt(TC_BASE^2 + TC_GRAIN^2)`.
pub const TC_NORM: f32 = 0.814;
/// Tails shorter than this (ms) are treated as crisp hits.
pub const TC_SHORT_MS: i32 = 200;
pub const TC_EARLY: f32 = 0.8;
pub const TC_HIT: f32 = 0.24;
/// Temporary fallback level (-16 dB) before native rumble arrives.
pub const TC_LEVEL0: f32 = 0.16;
/// Soft-clipper ceiling matching `DUALSENSE_OUTPUT_CEILING`.
pub const TC_CEIL: f32 = 0.8;
const TC_PI: f64 = std::f64::consts::PI;
const TC_G: i32 = 1056;
const TC_RING: usize = 2048;
pub const TC_VOICES: usize = 4;
/// Fixed ring-buffer capacity (samples) per voice.
pub const TC_QUEUE_CAP: usize = 8192;
pub const TC_WAIT_MAX_MS: i32 = 2000;

static HANN_LUT: LazyLock<[f32; TC_G as usize]> = LazyLock::new(|| {
    let mut lut = [0.0f32; TC_G as usize];
    for (n, v) in lut.iter_mut().enumerate() {
        *v = (0.5 - 0.5 * (2.0 * TC_PI * n as f64 / (TC_G - 1) as f64).cos()) as f32;
    }
    lut
});

/// Acoustic descriptors of one sound clip, measured once by `touch_look`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TouchInfo {
    /// Share of energy below 600 Hz (0..=1).
    pub low: f32,
    /// Carrier frequency for sharp transients (60..=200 Hz).
    pub hz: f32,
    /// Decay time from peak to -20 dB above 250 Hz (ms).
    pub tail_ms: i32,
    /// Time to first half-peak of the touch signal (ms).
    pub hit_ms: i32,
    /// Inverse of maximum 50 ms RMS of the touch channel (0 when silent).
    pub sound: f32,
    /// Inverse of maximum 50 ms RMS of the grain channel (0 when silent or short).
    pub grain: f32,
}

#[derive(Debug, Clone, Copy, Default)]
struct TcBq {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl TcBq {
    #[inline]
    fn make(high: bool, hz: f64) -> Self {
        let w = 2.0 * TC_PI * hz / TC_RATE as f64;
        let c = w.cos();
        let al = w.sin() / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + al;
        let b1 = if high { -(1.0 + c) } else { 1.0 - c };
        let b0 = if high { (1.0 + c) / 2.0 } else { b1 / 2.0 };
        Self {
            b0: (b0 / a0) as f32,
            b1: (b1 / a0) as f32,
            b2: (b0 / a0) as f32,
            a1: (-2.0 * c / a0) as f32,
            a2: ((1.0 - al) / a0) as f32,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn step(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[inline]
fn tc_soft(x: f32) -> f32 {
    TC_CEIL * (x / TC_CEIL).tanh()
}

#[inline]
fn tc_coef(ms: f64) -> f32 {
    (1.0 - (-1000.0 / (ms * TC_RATE as f64)).exp()) as f32
}

#[inline]
fn tc_follow(e: f32, a: f32, up: f32, dn: f32) -> f32 {
    e + (a - e) * if a > e { up } else { dn }
}

#[inline]
fn tc_short(ms: f32) -> f32 {
    let inp = (ms + 18.0) / 4.0;
    let ramp = inp.clamp(0.0, 1.0);
    let tail = if ms < 15.0 {
        1.0
    } else {
        (-(ms - 15.0) / 18.0).exp()
    };
    ramp * tail
}

/// Precomputed one-pole and biquad coefficients so runtime execution performs no extra setup math.
#[derive(Debug, Clone, Copy)]
struct TouchCoefs {
    nu: f32,
    nd: f32,
    av: f32,
    off: f32,
    ch: f32,
    cd: f32,
    lc: f32,
    snd_up: f32,
    snd_dn: f32,
    hp40: TcBq,
    lp500: TcBq,
    lp150: TcBq,
    hp600: TcBq,
    hp60: TcBq,
    lp450: TcBq,
}

impl TouchCoefs {
    fn new() -> Self {
        Self {
            nu: tc_coef(3.0),
            nd: tc_coef(25.0),
            av: tc_coef(25.0),
            off: tc_coef(20.0),
            ch: tc_coef(4.0),
            cd: tc_coef(1.0),
            lc: tc_coef(3.0),
            snd_up: tc_coef(0.5),
            snd_dn: tc_coef(5.0),
            hp40: TcBq::make(true, 40.0),
            lp500: TcBq::make(false, 500.0),
            lp150: TcBq::make(false, 150.0),
            hp600: TcBq::make(true, 600.0),
            hp60: TcBq::make(true, 60.0),
            lp450: TcBq::make(false, 450.0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TcSound {
    h: TcBq,
    l1: TcBq,
    l2: TcBq,
    sh: TcBq,
    hi: TcBq,
    o1: TcBq,
    env: f32,
    pk: f32,
    ph: f64,
}

impl TcSound {
    fn new(c: &TouchCoefs) -> Self {
        Self {
            h: c.hp40,
            l1: c.lp500,
            l2: c.lp500,
            sh: c.lp150,
            hi: c.hp600,
            o1: c.lp500,
            env: 0.0,
            pk: 0.0,
            ph: 0.0,
        }
    }

    #[inline]
    fn reset(&mut self, c: &TouchCoefs) {
        *self = Self::new(c);
    }

    #[inline]
    fn step(&mut self, t: &TouchInfo, x: f32, up: f32, dn: f32) -> f32 {
        let lo = self.l2.step(self.l1.step(self.h.step(x)));
        let a = self.hi.step(x).abs();
        let was = self.env;
        self.env = tc_follow(was, a, up, dn);
        if was < self.pk * 0.05 && self.env > was {
            self.ph = 0.0;
        }
        self.pk = (self.pk * 0.99998).max(self.env);
        let y = self.o1.step(
            t.low.sqrt() * (lo + self.sh.step(lo))
                + (1.0 - t.low).sqrt() * 1.6 * self.env * (self.ph.cos() as f32),
        );
        self.ph += 2.0 * TC_PI * t.hz as f64 / TC_RATE as f64;
        if self.ph > 2.0 * TC_PI {
            self.ph -= 2.0 * TC_PI;
        }
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct GrainSlot {
    from: i32,
    n: i32,
}

struct TcDown {
    buf: Box<[f32]>,
    at: i32,
    next: i32,
    g: [GrainSlot; 4],
    rng: u32,
}

impl TcDown {
    fn new(seed: u32) -> Self {
        Self {
            buf: vec![0.0; TC_RING].into_boxed_slice(),
            at: 0,
            next: 0,
            g: [GrainSlot { from: 0, n: TC_G }; 4],
            rng: seed,
        }
    }

    fn reset(&mut self, seed: u32) {
        self.buf.fill(0.0);
        self.at = 0;
        self.next = 0;
        self.g = [GrainSlot { from: 0, n: TC_G }; 4];
        self.rng = seed;
    }

    #[inline]
    fn step(&mut self, q: i32, x: f32) -> f32 {
        self.buf[(self.at as usize) & (TC_RING - 1)] = x;
        if self.at >= self.next {
            for slot in &mut self.g {
                if slot.n >= TC_G {
                    slot.from = self.at;
                    slot.n = 0;
                    break;
                }
            }
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            self.next = self.at
                + ((TC_G / 2) as f64 * (0.7 + 0.6 * (self.rng as f64 / 4_294_967_296.0))) as i32;
        }
        let lut = &*HANN_LUT;
        let mut y = 0.0f32;
        let mut c = 0.0f32;
        for slot in &mut self.g {
            if slot.n >= TC_G {
                continue;
            }
            let n = slot.n;
            slot.n += 1;
            let i = slot.from + n / q;
            let f = (n % q) as f32 / q as f32;
            let w = lut[n as usize];
            let a = self.buf[(i as usize) & (TC_RING - 1)];
            let b = if i < self.at {
                self.buf[((i + 1) as usize) & (TC_RING - 1)]
            } else {
                a
            };
            y += w * (a + (b - a) * f);
            c += w;
        }
        self.at = self.at.saturating_add(1);
        y / c.max(0.3)
    }
}

struct TcGrain {
    d: [TcDown; 2],
    hp: [TcBq; 2],
    lp: [TcBq; 2],
}

impl TcGrain {
    fn new(c: &TouchCoefs) -> Self {
        Self {
            d: [TcDown::new(264), TcDown::new(265)],
            hp: [c.hp60, c.hp60],
            lp: [c.lp450, c.lp450],
        }
    }

    fn reset(&mut self, c: &TouchCoefs) {
        self.d[0].reset(264);
        self.d[1].reset(265);
        self.hp = [c.hp60, c.hp60];
        self.lp = [c.lp450, c.lp450];
    }

    #[inline]
    fn step(&mut self, x: f32) -> f32 {
        let mut y = x + self.d[0].step(2, x) + self.d[1].step(4, x);
        for i in 0..2 {
            let hp = self.hp[i].step(y);
            y = self.lp[i].step(hp);
        }
        y
    }
}

#[derive(Default)]
struct TcLoud {
    part: [f64; 10],
    cur: f64,
    k: usize,
    at: usize,
    most: f32,
}

impl TcLoud {
    #[inline]
    fn push(&mut self, y: f32) {
        self.cur += (y as f64) * (y as f64);
        self.k += 1;
        if self.k < (TC_RATE as usize) / 200 {
            return;
        }
        self.part[self.at] = self.cur;
        self.at = (self.at + 1) % 10;
        self.cur = 0.0;
        self.k = 0;
        let s: f64 = self.part.iter().sum();
        self.most = self.most.max((s / (TC_RATE / 20) as f64).sqrt() as f32);
    }
}

/// Measures a mono 48 kHz sound clip once (off the audio thread) and returns its `TouchInfo`.
pub fn touch_look(x: &[f32]) -> TouchInfo {
    let mut t = TouchInfo {
        low: 0.0,
        hz: 60.0,
        tail_ms: 0,
        hit_ms: 0,
        sound: 0.0,
        grain: 0.0,
    };
    let n = x.len().min(TC_LOOK);
    if n < 48 {
        return t;
    }
    let coefs = TouchCoefs::new();
    let sample_at = |i: usize| -> f32 {
        let v = x[i];
        if v.is_finite() {
            v
        } else {
            0.0
        }
    };
    let mut h = TcBq::make(true, 40.0);
    let mut l = TcBq::make(false, 600.0);
    let mut s = TcBq::make(true, 250.0);
    let mut all = 1e-12_f64;
    let mut low = 0.0_f64;
    let mut d = 0.0_f64;
    let mut e = 1e-12_f64;
    let mut p = 0.0_f32;
    let mut env = 0.0_f32;
    let mut pk = 0.0_f32;
    let mut at = 0_i32;
    let mut last = 0_i32;
    let dn = tc_coef(6.0);
    let up = tc_coef(0.5);

    for i in 0..n {
        let xi = sample_at(i);
        let a = h.step(xi);
        let b = l.step(a);
        all += (a as f64) * (a as f64);
        low += (b as f64) * (b as f64);
        let diff = (xi - p) as f64;
        d += diff * diff;
        e += (xi as f64) * (xi as f64);
        p = xi;
    }
    if e < 1e-6 * (n as f64) * 1e-3 {
        return t;
    }
    t.low = (low / all).min(1.0) as f32;
    t.hz = (60.0
        * (((d / e).sqrt() / 2.0).min(1.0).asin() * (TC_RATE as f64) / TC_PI / 1000.0).powf(0.6))
    .clamp(60.0, 200.0) as f32;

    // Tail length from the speaker-audible band (> 250 Hz).
    let mut s2 = s;
    for i in 0..n {
        let xi = sample_at(i);
        env = tc_follow(env, s.step(xi).abs(), up, dn);
        if env > pk {
            pk = env;
            at = i as i32;
        }
    }
    env = 0.0;
    for i in 0..n {
        let xi = sample_at(i);
        env = tc_follow(env, s2.step(xi).abs(), up, dn);
        if env > pk * 0.1 {
            last = i as i32;
        }
    }
    t.tail_ms = (last - at) / 48;

    // Hit onset: first time the touch envelope reaches half its peak.
    let coef1 = tc_coef(1.0);
    let mut c = TcSound::new(&coefs);
    env = 0.0;
    pk = 0.0;
    for i in 0..n {
        let xi = sample_at(i);
        env = tc_follow(
            env,
            c.step(&t, xi, coefs.snd_up, coefs.snd_dn).abs(),
            coef1,
            dn,
        );
        pk = pk.max(env);
    }
    c.reset(&coefs);
    env = 0.0;
    let mut hit = 0_i32;
    for i in 0..n {
        let xi = sample_at(i);
        env = tc_follow(
            env,
            c.step(&t, xi, coefs.snd_up, coefs.snd_dn).abs(),
            coef1,
            dn,
        );
        if env > pk * 0.5 {
            hit = i as i32;
            break;
        }
    }
    t.hit_ms = hit / 48;

    let mut la = TcLoud::default();
    let mut lb = TcLoud::default();
    let mut g = TcGrain::new(&coefs);
    c.reset(&coefs);
    let cut = t.tail_ms < TC_SHORT_MS;
    for i in 0..(n + (TC_RATE as usize) / 20) {
        let inp = if i < n { sample_at(i) } else { 0.0 };
        let scale = if cut {
            tc_short(i as f32 / 48.0 - t.hit_ms as f32)
        } else {
            1.0
        };
        la.push(c.step(&t, inp, coefs.snd_up, coefs.snd_dn) * scale);
        if !cut {
            lb.push(g.step(inp));
        }
    }
    t.sound = if la.most > 1e-5 { 1.0 / la.most } else { 0.0 };
    t.grain = if lb.most > 1e-5 { 1.0 / lb.most } else { 0.0 };
    t
}

fn sanitize_info(info: &TouchInfo) -> Option<TouchInfo> {
    if !info.sound.is_finite()
        || info.sound <= 0.0
        || !info.low.is_finite()
        || !info.hz.is_finite()
        || !info.grain.is_finite()
    {
        return None;
    }
    Some(TouchInfo {
        low: info.low.clamp(0.0, 1.0),
        hz: info.hz.clamp(0.0, 24_000.0),
        tail_ms: info.tail_ms,
        hit_ms: info.hit_ms,
        sound: info.sound,
        grain: if info.grain > 0.0 { info.grain } else { 0.0 },
    })
}

struct TcVoice {
    on: bool,
    i: i32,
    quiet: i32,
    came: bool,
    t: TouchInfo,
    s: TcSound,
    g: TcGrain,
    fixed: f32,
    wait: i32,
    open: f32,
    lvl: f32,
}

impl TcVoice {
    fn new(c: &TouchCoefs) -> Self {
        Self {
            on: false,
            i: 0,
            quiet: 0,
            came: false,
            t: TouchInfo::default(),
            s: TcSound::new(c),
            g: TcGrain::new(c),
            fixed: 0.0,
            wait: 0,
            open: 0.0,
            lvl: 0.0,
        }
    }

    fn clear(&mut self) {
        self.on = false;
        self.i = 0;
        self.quiet = 0;
        self.came = false;
        self.fixed = 0.0;
        self.wait = 0;
        self.open = 0.0;
        self.lvl = 0.0;
    }

    fn start(&mut self, c: &TouchCoefs, t: &TouchInfo, wait_ms: i32, fixed: f32) {
        self.on = true;
        self.i = 0;
        self.quiet = 0;
        self.came = false;
        self.t = *t;
        self.s.reset(c);
        self.g.reset(c);
        self.fixed = fixed;
        self.wait = wait_ms * 48;
        self.open = 1.0;
        self.lvl = 0.0;
    }
}

/// Single-channel sound-shaped rumble processor (4 voices).
pub struct Touch {
    v: [TcVoice; TC_VOICES],
    nenv: f32,
    avg: f32,
    lvl: f32,
    nmin: f32,
    cut: f32,
    mix: f32,
    nquiet: i32,
    held: bool,
    age: i32,
    coefs: TouchCoefs,
}

impl Default for Touch {
    fn default() -> Self {
        Self::new()
    }
}

impl Touch {
    pub fn new() -> Self {
        let coefs = TouchCoefs::new();
        Self {
            v: [
                TcVoice::new(&coefs),
                TcVoice::new(&coefs),
                TcVoice::new(&coefs),
                TcVoice::new(&coefs),
            ],
            nenv: 0.0,
            avg: 0.0,
            lvl: 0.0,
            nmin: 0.0,
            cut: 1.0,
            mix: 0.0,
            nquiet: 0,
            held: false,
            age: 0,
            coefs,
        }
    }

    pub fn reset(&mut self) {
        for v in &mut self.v {
            v.clear();
        }
        self.nenv = 0.0;
        self.avg = 0.0;
        self.lvl = 0.0;
        self.nmin = 0.0;
        self.cut = 1.0;
        self.mix = 0.0;
        self.nquiet = 0;
        self.held = false;
        self.age = 0;
    }

    #[inline]
    fn any_voice_on(&self) -> bool {
        self.v.iter().any(|v| v.on)
    }

    /// Starts one voice in the first free slot, or replaces the oldest slot when all 4 are busy.
    /// Returns slot index `0..TC_VOICES`, or `None` when `t` is silent/invalid.
    pub fn hit(&mut self, t: &TouchInfo, wait_ms: i32, fixed: f32) -> Option<usize> {
        let t = sanitize_info(t)?;
        let wait_ms = wait_ms.clamp(0, TC_WAIT_MAX_MS);
        let fixed = if fixed.is_finite() && fixed > 0.0 {
            fixed
        } else {
            0.0
        };
        let mut k = 0;
        for i in 0..TC_VOICES {
            if !self.v[i].on {
                k = i;
                break;
            }
            if self.v[i].i > self.v[k].i {
                k = i;
            }
        }
        self.v[k].start(&self.coefs, &t, wait_ms, fixed);
        Some(k)
    }

    fn hit_at(&mut self, k: usize, t: &TouchInfo, wait_ms: i32, fixed: f32) {
        self.v[k].start(&self.coefs, t, wait_ms, fixed);
    }

    /// Processes a block of `nat.len()` samples into `out` (reference signature).
    pub fn run(&mut self, x: [Option<&[f32]>; TC_VOICES], nat: &[f32], out: &mut [f32]) {
        let n = nat.len().min(out.len());
        for i in 0..n {
            let mut s = [None; TC_VOICES];
            for k in 0..TC_VOICES {
                if let Some(slice) = x[k] {
                    if i < slice.len() {
                        s[k] = Some(slice[i]);
                    }
                }
            }
            out[i] = self.step_inner(s, nat[i]);
        }
    }

    /// Processes one motor sample scaled by `vol_scale` (`volume_percent / 100`).
    /// When inactive (`!any_voice_on && mix == 0 && cut == 1 && !held`), keeps native rumble
    /// tracking running and returns `raw` bit-for-bit unchanged (no divide/multiply round-trip).
    #[inline]
    pub fn step_scaled(&mut self, x: [Option<f32>; TC_VOICES], raw: f32, vol_scale: f32) -> f32 {
        let bypass = !self.any_voice_on() && self.mix == 0.0 && self.cut == 1.0 && !self.held;
        let r = if raw.is_finite() {
            raw / vol_scale
        } else {
            0.0
        };
        let y = self.step_inner(x, r);
        if bypass && raw.is_finite() {
            raw
        } else {
            y * vol_scale
        }
    }

    #[inline]
    fn step_inner(&mut self, x: [Option<f32>; TC_VOICES], nat: f32) -> f32 {
        let r = if nat.is_finite() { nat } else { 0.0 };
        let c = self.coefs;
        self.nenv = tc_follow(self.nenv, r * r, c.nu, c.nd);
        let nl = self.nenv.sqrt();
        self.age = if nl > 0.02 {
            self.age.saturating_add(1)
        } else {
            0
        };
        self.avg += (r * r - self.avg) * c.av;
        let any_on = self.any_voice_on();
        let early = if any_on && self.age > 0 && self.age < 48 * 40 {
            (self.avg / (1.0 - (-(self.age as f32 / 48.0 + 4.0) / 25.0).exp())).sqrt() * TC_EARLY
        } else {
            0.0
        };
        let decay = if self.mix > 0.5 { 1.0 } else { 0.9998 };
        let steady = if self.age > 48 * 40 {
            self.avg.sqrt()
        } else {
            0.0
        };
        self.lvl = (self.lvl * decay).max(steady);
        let lv = self.lvl.max(if self.age < 48 * 40 { early } else { 0.0 });

        let mut touch = 0.0f32;
        let mut keep = 1.0f32;
        let mut on = false;

        if any_on {
            for (k, &sample) in x.iter().enumerate() {
                let v = &mut self.v[k];
                if !v.on {
                    continue;
                }
                let has_sample = sample.is_some();
                let inp = match sample {
                    Some(s) if s.is_finite() => s,
                    _ => 0.0,
                };
                let cut = v.t.tail_ms < TC_SHORT_MS;
                let ms = v.i as f32 / 48.0 - v.t.hit_ms as f32;
                if nl > 0.02 {
                    v.came = true;
                }
                let is_fixed = v.fixed > 0.0;
                if !is_fixed && !v.came && v.i > v.wait {
                    v.open += (0.0 - v.open) * c.off;
                }
                let base_want = if is_fixed {
                    v.fixed / TC_BOOST
                } else if v.came && lv > 0.03 {
                    if cut && self.age < 48 * 15 {
                        lv.max(TC_HIT.min(2.5 * lv))
                    } else {
                        lv
                    }
                } else if cut {
                    TC_HIT
                } else {
                    TC_LEVEL0
                };
                let want = base_want * v.open;
                v.lvl = if v.i != 0 {
                    v.lvl + (want - v.lvl) * c.lc
                } else {
                    want
                };
                let g = if cut { tc_short(ms) } else { 1.0 };
                let mut y = TC_SOUND * v.s.step(&v.t, inp, c.snd_up, c.snd_dn) * v.t.sound * g;
                if !cut {
                    y = (TC_BASE * y + TC_GRAIN * v.g.step(inp) * v.t.grain) / TC_NORM;
                }
                touch += y * v.lvl;
                if !is_fixed {
                    on = true;
                    if cut {
                        if g < keep && ms > 0.0 {
                            keep = g;
                        }
                    } else {
                        keep = keep.min(TC_BASE / TC_NORM);
                    }
                    if cut && ms > 15.0 {
                        self.held = true;
                        self.nmin = nl;
                    }
                }
                v.i = v.i.saturating_add(1);
                v.quiet = if has_sample {
                    0
                } else {
                    v.quiet.saturating_add(1)
                };
                if v.open < 0.001 || v.quiet > 48 * 60 || (cut && ms > 150.0) {
                    v.on = false;
                }
            }
        }

        if self.held {
            self.nmin = self.nmin.min(nl);
            self.nquiet = if nl < 0.003 {
                self.nquiet.saturating_add(1)
            } else {
                0
            };
            if self.nquiet > 48 * 20 || nl > 2.0 * self.nmin + 0.03 {
                self.held = false;
                self.nquiet = 0;
            } else if !on || keep > 0.999 {
                keep = 0.0;
            }
        }

        self.cut += (keep - self.cut) * if keep < self.cut { c.cd } else { c.ch };
        self.mix += ((if on { 1.0 } else { 0.0 }) - self.mix) * c.ch;
        let nn = r * self.cut * (1.0 + (TC_NATIVE * TC_BOOST - 1.0) * self.mix);
        let w = nn + touch * TC_BOOST;
        let out = if touch == 0.0 && self.mix < 1e-4 {
            r * self.cut
        } else {
            // While `mix` ramps up, the two unblended parts can add up past the ceiling.
            (tc_soft(w) * self.mix + (nn + tc_soft(touch * TC_BOOST)) * (1.0 - self.mix))
                .clamp(-TC_CEIL, TC_CEIL)
        };
        if self.mix < 1e-4 {
            self.mix = 0.0;
        }
        if keep == 1.0 && self.cut > 0.9999 {
            self.cut = 1.0;
        }
        out
    }
}

struct VoiceQueue {
    buf: Box<[f32]>,
    head: usize,
    len: usize,
    id: i32,
}

impl VoiceQueue {
    fn new() -> Self {
        Self {
            buf: vec![0.0; TC_QUEUE_CAP].into_boxed_slice(),
            head: 0,
            len: 0,
            id: 0,
        }
    }

    fn reset(&mut self, id: i32) {
        self.head = 0;
        self.len = 0;
        self.id = id;
    }

    fn push(&mut self, samples: &[f32]) -> usize {
        let free = TC_QUEUE_CAP - self.len;
        let n = samples.len().min(free);
        if n == 0 {
            return 0;
        }
        let tail = (self.head + self.len) & (TC_QUEUE_CAP - 1);
        let first = n.min(TC_QUEUE_CAP - tail);
        self.buf[tail..tail + first].copy_from_slice(&samples[..first]);
        let rem = n - first;
        if rem > 0 {
            self.buf[..rem].copy_from_slice(&samples[first..n]);
        }
        self.len += n;
        n
    }

    #[inline]
    fn pop(&mut self) -> Option<f32> {
        if self.len == 0 {
            return None;
        }
        let v = self.buf[self.head];
        self.head = (self.head + 1) & (TC_QUEUE_CAP - 1);
        self.len -= 1;
        Some(v)
    }
}

/// Stereo `Touch` pair (left + right actuators) sharing 4 mono 8192-sample input queues.
/// Allocated once in a `Box` by `DualSenseHapticsDsp::new`; zero heap allocations afterwards.
pub struct TouchPair {
    left: Touch,
    right: Touch,
    queues: [VoiceQueue; TC_VOICES],
    next_id: i32,
}

impl Default for TouchPair {
    fn default() -> Self {
        Self::new()
    }
}

impl TouchPair {
    pub fn new() -> Self {
        Self {
            left: Touch::new(),
            right: Touch::new(),
            queues: [
                VoiceQueue::new(),
                VoiceQueue::new(),
                VoiceQueue::new(),
                VoiceQueue::new(),
            ],
            next_id: 1,
        }
    }

    fn alloc_id(&mut self) -> i32 {
        loop {
            let id = self.next_id;
            self.next_id = if self.next_id == i32::MAX {
                1
            } else {
                self.next_id + 1
            };
            if !self.queues.iter().any(|q| q.id == id) {
                return id;
            }
        }
    }

    /// Starts a sound on both sides. Returns a positive voice id, or `0` when silent/invalid.
    pub fn hit(&mut self, info: &TouchInfo, wait_ms: i32, fixed: f32) -> i32 {
        let Some(info) = sanitize_info(info) else {
            return 0;
        };
        let wait_ms = wait_ms.clamp(0, TC_WAIT_MAX_MS);
        let fixed = if fixed.is_finite() && fixed > 0.0 {
            fixed
        } else {
            0.0
        };
        let mut k = 0;
        for i in 0..TC_VOICES {
            if !self.left.v[i].on && !self.right.v[i].on {
                k = i;
                break;
            }
            let age_i = self.left.v[i].i.max(self.right.v[i].i);
            let age_k = self.left.v[k].i.max(self.right.v[k].i);
            if age_i > age_k {
                k = i;
            }
        }
        let id = self.alloc_id();
        self.left.hit_at(k, &info, wait_ms, fixed);
        self.right.hit_at(k, &info, wait_ms, fixed);
        self.queues[k].reset(id);
        id
    }

    /// Appends mono 48 kHz samples to an active voice's ring buffer.
    /// Returns the number of samples accepted (0 if `id` is unknown, expired, or buffer full).
    pub fn push(&mut self, id: i32, samples: &[f32]) -> i32 {
        if id <= 0 {
            return 0;
        }
        for k in 0..TC_VOICES {
            if self.queues[k].id == id && (self.left.v[k].on || self.right.v[k].on) {
                return self.queues[k].push(samples) as i32;
            }
        }
        0
    }

    /// Clears all voices, queues, and smoothing state on both sides.
    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        for q in &mut self.queues {
            q.reset(0);
        }
    }

    /// Processes one stereo pair of motor samples.
    #[inline]
    pub fn step(&mut self, raw_l: f32, raw_r: f32, vol_scale: f32) -> (f32, f32) {
        let mut x = [None; TC_VOICES];
        for (k, slot) in x.iter_mut().enumerate() {
            if self.left.v[k].on || self.right.v[k].on {
                *slot = self.queues[k].pop();
            } else if self.queues[k].id != 0 {
                self.queues[k].reset(0);
            }
        }
        let l = self.left.step_scaled(x, raw_l, vol_scale);
        let r = self.right.step_scaled(x, raw_r, vol_scale);
        for k in 0..TC_VOICES {
            if self.queues[k].id != 0 && !self.left.v[k].on && !self.right.v[k].on {
                self.queues[k].reset(0);
            }
        }
        (l, r)
    }
}
