//! Trackpad tones of Valve pads: Steam Deck (feature report 0xEA) and Steam Controller 2026 (0x83 / 0x82).
//! One frequency per side at a time, always with a finite length, never above 0 dB.

pub const TONE_MAX_SIZE: usize = 65;
const TONE_MS: u16 = 250;
const REFRESH_US: i64 = 150_000;
const MIN_GAP_US: i64 = 30_000;
/// Safe rate of 0x83 over Bluetooth.
const TRACKPAD_GAP_US: i64 = 40_000;
/// The Deck actuators are weak below this.
const DECK_MIN_HZ: f32 = 100.0;
const IDLE_US: i64 = 1_000_000;
const MIN_AMP: f32 = 0.03;
const MIN_GAIN_DB: f32 = -23.0;
const DECK_GAIN_EXP: f32 = 0.6;
const BAND_SWITCH: f32 = 1.25;
/// Shell rattle bands of the Steam Controller 2026 (Hz).
const RATTLE_HZ: [(f32, f32); 3] = [(160.0, 170.0), (260.0, 270.0), (500.0, 540.0)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneKind {
    Deck,
    Trackpad,
}

#[derive(Debug, Clone, Copy, Default)]
struct Sample {
    al: f32,
    fl: f32,
    ah: f32,
    fh: f32,
}

impl Sample {
    fn peak(&self) -> f32 {
        self.al.max(self.ah)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Side {
    now: Sample,
    peak: Sample,
    pushed_us: Option<i64>,
    sent_us: Option<i64>,
    sent: Option<(u16, i8)>,
    high: bool,
}

#[derive(Debug, Clone)]
pub struct ValveTone {
    kind: ToneKind,
    sides: [Side; 2],
    first: usize,
}

fn amp(a: f32) -> f32 {
    if a.is_finite() {
        a.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn hz(f: f32, default: f32, lo: f32, hi: f32) -> f32 {
    if f.is_finite() && f > 0.0 { f } else { default }.clamp(lo, hi)
}

impl ValveTone {
    pub fn new(kind: ToneKind) -> Self {
        Self {
            kind,
            sides: [Side::default(); 2],
            first: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn push_half_sample(
        &mut self,
        now_us: i64,
        is_right: bool,
        al: f32,
        fl: f32,
        ah: f32,
        fh: f32,
    ) {
        let low = match self.kind {
            ToneKind::Deck => amp(al),
            ToneKind::Trackpad => 0.0,
        };
        let s = Sample {
            al: low,
            fl: hz(fl, 160.0, DECK_MIN_HZ, 1000.0),
            ah: amp(ah),
            fh: match self.kind {
                ToneKind::Deck => hz(fh, 320.0, DECK_MIN_HZ, 1000.0),
                ToneKind::Trackpad => off_rattle(hz(fh, 320.0, 80.0, 1000.0)),
            },
        };
        let side = &mut self.sides[usize::from(is_right)];
        side.now = s;
        if s.peak() > side.peak.peak() {
            side.peak = s;
        }
        side.pushed_us = Some(now_us);
    }

    /// Writes at most one packet and returns its length, 0 when nothing is due.
    pub fn build_report(&mut self, now_us: i64, out: &mut [u8; TONE_MAX_SIZE]) -> usize {
        let gap = match self.kind {
            ToneKind::Deck => MIN_GAP_US,
            ToneKind::Trackpad => TRACKPAD_GAP_US,
        };
        for i in [self.first, 1 - self.first] {
            if let Some(tone) = self.sides[i].due(now_us, gap, self.kind) {
                self.first = 1 - i;
                return self.encode(i, tone, out);
            }
        }
        0
    }

    /// The packet that stops one side, whatever it plays.
    pub fn stop_report(&mut self, is_right: bool, out: &mut [u8; TONE_MAX_SIZE]) -> usize {
        self.sides[usize::from(is_right)] = Side::default();
        self.encode(usize::from(is_right), None, out)
    }

    fn encode(&self, side: usize, tone: Option<(u16, i8)>, out: &mut [u8; TONE_MAX_SIZE]) -> usize {
        out.fill(0);
        let (f, gain) = tone.unwrap_or_default();
        let (f, ms) = (f.to_le_bytes(), TONE_MS.to_le_bytes());
        match (self.kind, tone) {
            (ToneKind::Deck, _) => {
                out[1] = 0xEA;
                out[2] = 13;
                out[3] = side as u8;
                if tone.is_some() {
                    out[4] = 3;
                    out[6] = gain as u8;
                    out[7..9].copy_from_slice(&f);
                    out[9..11].copy_from_slice(&ms);
                }
                65
            }
            (ToneKind::Trackpad, Some(_)) => {
                out[..7].copy_from_slice(&[0x83, side as u8, gain as u8, f[0], f[1], ms[0], ms[1]]);
                10
            }
            (ToneKind::Trackpad, None) => {
                out[..2].copy_from_slice(&[0x82, side as u8]);
                4
            }
        }
    }
}

impl Side {
    fn due(&mut self, now_us: i64, gap_us: i64, kind: ToneKind) -> Option<Option<(u16, i8)>> {
        let since = self.sent_us.map_or(i64::MAX, |t| now_us.saturating_sub(t));
        if since < gap_us {
            return None;
        }
        if self
            .pushed_us
            .is_some_and(|t| now_us.saturating_sub(t) >= IDLE_US)
        {
            self.now = Sample::default();
            self.peak = Sample::default();
        }
        let s = if self.peak.peak() > self.now.peak() {
            self.peak
        } else {
            self.now
        };
        let want = self.tone(&s, kind);
        let send = match (self.sent, want) {
            (None, None) => false,
            (None, Some(_)) | (Some(_), None) => true,
            (Some((f0, g0)), Some((f, g))) => {
                since >= REFRESH_US
                    || (f32::from(f) - f32::from(f0)).abs() >= 0.03 * f32::from(f0)
                    || (g - g0).abs() >= 2
            }
        };
        self.peak = Sample::default();
        if !send {
            return None;
        }
        self.sent = want;
        self.sent_us = Some(now_us);
        Some(want)
    }

    fn tone(&mut self, s: &Sample, kind: ToneKind) -> Option<(u16, i8)> {
        if s.peak() < MIN_AMP {
            return None;
        }
        self.high = if self.high {
            s.al < s.ah * BAND_SWITCH
        } else {
            s.ah >= s.al * BAND_SWITCH
        };
        let (a, f) = if self.high {
            (s.ah, s.fh)
        } else {
            (s.al, s.fl)
        };
        let level = match kind {
            ToneKind::Deck => (s.al * s.al + s.ah * s.ah)
                .sqrt()
                .min(1.0)
                .powf(DECK_GAIN_EXP),
            ToneKind::Trackpad => a,
        };
        let db = (20.0 * level.max(1e-3).log10())
            .clamp(MIN_GAIN_DB, 0.0)
            .round() as i8;
        Some((f.round() as u16, db))
    }
}

fn off_rattle(f: f32) -> f32 {
    for (lo, hi) in RATTLE_HZ {
        if f > lo && f < hi {
            return if f - lo < hi - f { lo } else { hi };
        }
    }
    f
}
