pub const PRO2_FREQ_CODE_MAX: u16 = 1023;
pub const PRO2_AMP_CEILING_DEFAULT: u16 = 1002;
pub const PRO2_SLOT_US: i64 = 5_000;
pub const PRO2_REPORT_SIZE: usize = 64;

const PRO2_DEFAULT_HIGH_FREQ_HZ: f32 = 160.0;
const PRO2_DEFAULT_LOW_FREQ_HZ: f32 = 80.0;
// 1 s without a push: same silence watchdog as the other pads
const PRO2_IDLE_TIMEOUT_US: i64 = 1_000_000;
const PRO2_SLOTS_PER_REPORT: i64 = 3;
const PRO2_SILENT_TRAIL_PACKETS: u8 = 3;
const SLOT_HISTORY: usize = 8;

/// Converts frequency in Hz to 10-bit Switch 2 Pro HD Rumble 2 code (`0..=PRO2_FREQ_CODE_MAX`).
/// Non-finite inputs fall back to `default_hz`.
/// Maps `110 * 2^((code - 333) / 96)` (96 steps/octave, clamped to 9.935..=16034 Hz).
/// Matches Switch 2 console captures (ndeadly/switch2_controller_research) and nxnative PR #1349.
pub fn freq_code(hz: f32, default_hz: f32) -> u16 {
    let hz = if hz.is_finite() { hz } else { default_hz };
    let hz = (hz as f64).clamp(9.935, 16_034.0);
    let code = (96.0 * (hz / 110.0).log2() + 333.0)
        .floor()
        .clamp(0.0, 1023.0) as u16;
    if code >= PRO2_FREQ_CODE_MAX {
        return PRO2_FREQ_CODE_MAX;
    }
    let to_hz = |c: u16| 110.0 * ((c as f64 - 333.0) / 96.0).exp2();
    if (to_hz(code + 1) - hz).abs() < (to_hz(code) - hz).abs() {
        code + 1
    } else {
        code
    }
}

/// Linear, both bands together at most 0.98 of full, then scaled down together to `ceiling`.
pub fn amp_codes(low: f32, high: f32, ceiling: u16) -> (u16, u16) {
    let clean = |a: f32| {
        if a.is_finite() {
            (a as f64).clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let (low, high) = (clean(low), clean(high));
    let sum = low + high;
    let mut k = if sum > 1.0 { 0.98 / sum } else { 0.98 };
    let limit = ceiling.min(1023) as f64 / 1023.0;
    if sum * k > limit {
        k = limit / sum;
    }
    ((low * k * 1023.0) as u16, (high * k * 1023.0) as u16)
}

/// Packs one 40-bit (5-byte, little-endian) Switch 2 Pro HD Rumble 2 sample from 10-bit codes.
pub fn encode_sample(hf: u16, ha: u16, lf: u16, la: u16) -> [u8; 5] {
    let f = |v: u16| (v & 0x3FF) as u64;
    let x = f(lf) | f(la) << 10 | f(hf) << 20 | f(ha) << 30;
    let b = x.to_le_bytes();
    [b[0], b[1], b[2], b[3], b[4]]
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CodedSample {
    hf: u16,
    ha: u16,
    lf: u16,
    la: u16,
}

impl CodedSample {
    #[inline]
    fn is_silent(self) -> bool {
        self.ha == 0 && self.la == 0
    }

    #[inline]
    pub(crate) fn merge_peak(&mut self, other: Self) {
        if other.la > self.la {
            self.la = other.la;
            self.lf = other.lf;
        }
        if other.ha > self.ha {
            self.ha = other.ha;
            self.hf = other.hf;
        }
    }

    /// Scales both bands down together so their sum stays within `ceiling`.
    pub(crate) fn limit(&mut self, ceiling: u16) {
        let sum = u32::from(self.la) + u32::from(self.ha);
        let ceiling = u32::from(ceiling);
        if sum > ceiling {
            self.la = (u32::from(self.la) * ceiling / sum) as u16;
            self.ha = (u32::from(self.ha) * ceiling / sum) as u16;
        }
    }

    #[inline]
    fn encode(self) -> [u8; 5] {
        encode_sample(self.hf, self.ha, self.lf, self.la)
    }
}

/// One 16-byte block: header `0x70 | sequence`, then three 5-byte samples.
pub(crate) fn encode_block(tid: u8, samples: &[CodedSample; 3]) -> [u8; 16] {
    let mut out = [0u8; 16];
    out[0] = 0x70 | (tid & 0x0F);
    for (chunk, s) in out[1..].chunks_exact_mut(5).zip(samples) {
        chunk.copy_from_slice(&s.encode());
    }
    out
}

#[derive(Debug, Clone, Copy)]
struct SideState {
    held: CodedSample,
    held_slot: Option<i64>,
    slots: [Option<(i64, CodedSample)>; SLOT_HISTORY],
}

impl Default for SideState {
    fn default() -> Self {
        Self {
            held: CodedSample::default(),
            held_slot: None,
            slots: [None; SLOT_HISTORY],
        }
    }
}

impl SideState {
    fn clear(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn slot_index(slot: i64) -> usize {
        slot.rem_euclid(SLOT_HISTORY as i64) as usize
    }

    fn store_slot(&mut self, slot: i64, sample: CodedSample) {
        self.slots[Self::slot_index(slot)] = Some((slot, sample));
    }

    fn push(&mut self, slot: i64, sample: CodedSample) {
        match self.held_slot {
            None => {
                self.store_slot(slot, sample);
                self.held = sample;
                self.held_slot = Some(slot);
            }
            Some(prev) if slot == prev => {
                let idx = Self::slot_index(slot);
                if let Some((s, mut cur)) = self.slots[idx] {
                    if s == slot {
                        cur.merge_peak(sample);
                        self.slots[idx] = Some((slot, cur));
                    } else {
                        self.slots[idx] = Some((slot, sample));
                    }
                } else {
                    self.slots[idx] = Some((slot, sample));
                }
                self.held = sample;
            }
            Some(prev) if slot > prev => {
                let start = (prev + 1).max(slot - SLOT_HISTORY as i64);
                for k in start..slot {
                    self.store_slot(k, self.held);
                }
                self.store_slot(slot, sample);
                self.held = sample;
                self.held_slot = Some(slot);
            }
            Some(prev) => {
                if prev - slot < SLOT_HISTORY as i64 {
                    let idx = Self::slot_index(slot);
                    if let Some((s, mut cur)) = self.slots[idx] {
                        if s == slot {
                            cur.merge_peak(sample);
                            self.slots[idx] = Some((slot, cur));
                        }
                    } else {
                        self.slots[idx] = Some((slot, sample));
                    }
                }
            }
        }
    }

    fn sample_at(&self, target_slot: i64) -> CodedSample {
        let idx = Self::slot_index(target_slot);
        if let Some((s, v)) = self.slots[idx] {
            if s == target_slot {
                return v;
            }
        }
        if let Some(hs) = self.held_slot {
            if target_slot > hs {
                return self.held;
            }
        }
        CodedSample::default()
    }
}

/// Stateful 3-sample 5 ms bundler and USB report `0x02` builder for Switch 2 Pro Controller (057E:2069).
#[derive(Debug, Clone)]
pub struct Pro2Rumble {
    amp_ceiling: u16,
    tid: u8,
    silent_packets_sent: u8,
    anchor_slot: Option<i64>,
    last_push_us: Option<i64>,
    left: SideState,
    right: SideState,
}

impl Pro2Rumble {
    pub fn new(amp_ceiling: u16) -> Self {
        let ceiling = if amp_ceiling == 0 {
            PRO2_AMP_CEILING_DEFAULT
        } else {
            amp_ceiling.min(1023)
        };
        Self {
            amp_ceiling: ceiling,
            tid: 0,
            silent_packets_sent: PRO2_SILENT_TRAIL_PACKETS,
            anchor_slot: None,
            last_push_us: None,
            left: SideState::default(),
            right: SideState::default(),
        }
    }

    pub fn push_half_sample(
        &mut self,
        now_us: i64,
        is_right: bool,
        al: f32,
        fl: f32,
        ah: f32,
        fh: f32,
    ) {
        let (la, ha) = amp_codes(al, ah, self.amp_ceiling);
        let sample = CodedSample {
            hf: freq_code(fh, PRO2_DEFAULT_HIGH_FREQ_HZ),
            ha,
            lf: freq_code(fl, PRO2_DEFAULT_LOW_FREQ_HZ),
            la,
        };
        let slot = now_us.div_euclid(PRO2_SLOT_US);
        self.last_push_us = Some(now_us);

        if !sample.is_silent() && self.silent_packets_sent >= PRO2_SILENT_TRAIL_PACKETS {
            self.silent_packets_sent = 0;
            self.anchor_slot = Some(slot);
        }

        if is_right {
            self.right.push(slot, sample);
        } else {
            self.left.push(slot, sample);
        }
    }

    /// The next three 5 ms samples per side (`[left, right]`), or `None` when nothing must be sent.
    pub(crate) fn next_samples(&mut self, now_us: i64) -> Option<[[CodedSample; 3]; 2]> {
        if self.silent_packets_sent >= PRO2_SILENT_TRAIL_PACKETS {
            return None;
        }

        if let Some(lp) = self.last_push_us {
            if now_us.saturating_sub(lp) >= PRO2_IDLE_TIMEOUT_US {
                self.left.clear();
                self.right.clear();
            }
        }

        let cur_slot = now_us.div_euclid(PRO2_SLOT_US);
        let anchor = self.anchor_slot?;
        if !cur_slot
            .checked_sub(anchor)
            .is_some_and(|delta| delta >= PRO2_SLOTS_PER_REPORT)
        {
            return None;
        }

        let take = |s: &SideState| [3, 2, 1].map(|back| s.sample_at(cur_slot - back));
        let sides = [take(&self.left), take(&self.right)];

        if sides.iter().flatten().all(|s| s.is_silent()) {
            self.silent_packets_sent = self.silent_packets_sent.saturating_add(1);
            if self.silent_packets_sent >= PRO2_SILENT_TRAIL_PACKETS {
                self.anchor_slot = None;
            } else {
                self.anchor_slot = Some(cur_slot);
            }
        } else {
            self.silent_packets_sent = 0;
            self.anchor_slot = Some(cur_slot);
        }
        Some(sides)
    }

    /// Forgets the samples of one side (its next samples are silent).
    pub(crate) fn clear_side(&mut self, is_right: bool) {
        if is_right {
            self.right.clear();
        } else {
            self.left.clear();
        }
    }

    pub(crate) fn amp_ceiling(&self) -> u16 {
        self.amp_ceiling
    }

    pub fn build_report(&mut self, now_us: i64, out: &mut [u8; PRO2_REPORT_SIZE]) -> bool {
        let Some([left, right]) = self.next_samples(now_us) else {
            return false;
        };
        out.fill(0);
        out[0] = 0x02;
        out[1..17].copy_from_slice(&encode_block(self.tid, &left));
        out[17..33].copy_from_slice(&encode_block(self.tid, &right));
        self.tid = (self.tid + 1) & 0x0F;
        true
    }

    pub fn silent_report(&mut self, out: &mut [u8; PRO2_REPORT_SIZE]) {
        out.fill(0);
        out[0] = 0x02;
        let hdr = 0x70 | (self.tid & 0x0F);
        out[1] = hdr;
        out[17] = hdr;
        self.tid = (self.tid + 1) & 0x0F;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nx2::{set_nx2_mode, NX2_TEST_LOCK};

    fn decode_sample(b: &[u8]) -> (u16, u16, u16, u16) {
        let x = b.iter().rev().fold(0u64, |acc, &v| (acc << 8) | v as u64);
        let lf = (x & 0x3FF) as u16;
        let la = ((x >> 10) & 0x3FF) as u16;
        let hf = ((x >> 20) & 0x3FF) as u16;
        let ha = ((x >> 30) & 0x3FF) as u16;
        (hf, ha, lf, la)
    }

    #[test]
    fn encode_matches_console_capture() {
        let got = encode_sample(475, 91, 385, 247);
        assert_eq!(got, [0x81, 0xdd, 0xb3, 0xdd, 0x16]);
        assert_eq!(decode_sample(&got), (475, 91, 385, 247));
        assert_eq!(
            encode_sample(481, 0, 385, 0),
            [0x81, 0x01, 0x10, 0x1e, 0x00]
        );
    }

    #[test]
    fn freq_code_values_and_clamp() {
        assert_eq!(freq_code(1.0, 160.0), 0);
        assert_eq!(freq_code(110.0, 160.0), 333);
        assert_eq!(freq_code(160.0, 160.0), 385);
        assert_eq!(freq_code(320.0, 320.0), 481);
        assert_eq!(freq_code(1000.0, 160.0), 639);
        assert_eq!(freq_code(20_000.0, 160.0), 1023);
        assert_eq!(freq_code(f32::NAN, 160.0), 385);
        assert_eq!(freq_code(f32::INFINITY, 80.0), 289);
    }

    #[test]
    fn amp_code_scaling_and_non_finite() {
        assert_eq!(amp_codes(0.2, 0.1, 450), (200, 100));
        assert_eq!(amp_codes(1.0, 0.0, 450), (450, 0));
        assert_eq!(amp_codes(0.5, 0.5, 450), (225, 225));
        assert_eq!(amp_codes(f32::NAN, 0.1, 450), (0, 100));
        assert_eq!(amp_codes(f32::NEG_INFINITY, f32::NAN, 450), (0, 0));
        assert_eq!(amp_codes(1.0, 0.0, 2000), (1002, 0));
    }

    #[test]
    fn bundles_three_distinct_samples_and_wraps_tid() {
        let _g = NX2_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_nx2_mode(0);

        let mut p = Pro2Rumble::new(0);
        p.push_half_sample(0, false, 0.1, 80.0, 0.2, 160.0);
        p.push_half_sample(5_000, false, 0.3, 90.0, 0.4, 200.0);
        p.push_half_sample(10_000, false, 0.5, 100.0, 0.6, 240.0);

        let mut out = [0u8; PRO2_REPORT_SIZE];
        assert!(!p.build_report(10_000, &mut out));
        assert!(p.build_report(15_000, &mut out));
        assert_eq!(out[0], 0x02);
        assert_eq!(out[1], 0x70);
        assert_eq!(out[17], 0x70);

        let l0 = decode_sample(&out[2..7]);
        let l1 = decode_sample(&out[7..12]);
        let l2 = decode_sample(&out[12..17]);
        assert_eq!(l0.1, amp_codes(0.1, 0.2, PRO2_AMP_CEILING_DEFAULT).1);
        assert_eq!(l1.1, amp_codes(0.3, 0.4, PRO2_AMP_CEILING_DEFAULT).1);
        assert_eq!(l2.1, amp_codes(0.5, 0.6, PRO2_AMP_CEILING_DEFAULT).1);
        assert_ne!(l0, l1);
        assert_ne!(l1, l2);

        // Right block must remain silent when only left was pushed
        for s in [&out[18..23], &out[23..28], &out[28..33]] {
            let (_, ha, _, la) = decode_sample(s);
            assert_eq!((ha, la), (0, 0));
        }

        // Verify tid increments and wraps after 15 -> 0
        for expected_tid in 1u8..=15 {
            assert!(p.build_report(15_000 + expected_tid as i64 * 15_000, &mut out));
            assert_eq!(out[1], 0x70 | expected_tid);
            assert_eq!(out[17], 0x70 | expected_tid);
        }
        assert!(p.build_report(15_000 + 16 * 15_000, &mut out));
        assert_eq!(out[1], 0x70);
        assert_eq!(out[17], 0x70);

        set_nx2_mode(0);
    }

    #[test]
    fn emits_three_silent_reports_after_vibration_then_stops() {
        let _g = NX2_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_nx2_mode(0);

        let mut p = Pro2Rumble::new(450);
        p.push_half_sample(0, false, 0.5, 80.0, 0.0, 160.0);
        let mut out = [0u8; PRO2_REPORT_SIZE];
        assert!(p.build_report(15_000, &mut out));
        assert_eq!(decode_sample(&out[2..7]).3, amp_codes(0.5, 0.0, 450).0);

        p.push_half_sample(15_000, false, 0.0, 80.0, 0.0, 160.0);
        for step in 0..3 {
            let t = 30_000 + step * 15_000;
            assert!(p.build_report(t, &mut out), "silent packet {step}");
            for s in [
                &out[2..7],
                &out[7..12],
                &out[12..17],
                &out[18..23],
                &out[23..28],
                &out[28..33],
            ] {
                let (_, ha, _, la) = decode_sample(s);
                assert_eq!((ha, la), (0, 0));
            }
        }
        assert!(!p.build_report(75_000, &mut out));
        set_nx2_mode(0);
    }

    #[test]
    fn late_build_takes_newest_three_slots_without_backlog() {
        let _g = NX2_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_nx2_mode(0);

        let mut p = Pro2Rumble::new(450);
        let amps = [
            0.05f32, 0.10, 0.15, 0.20, 0.25, 0.30, 0.35, 0.40, 0.45, 0.50,
        ];
        for (i, &a) in amps.iter().enumerate() {
            p.push_half_sample(i as i64 * 5_000, false, a, 80.0, 0.0, 160.0);
        }

        let mut out = [0u8; PRO2_REPORT_SIZE];
        assert!(p.build_report(50_000, &mut out));
        assert_eq!(decode_sample(&out[2..7]).3, amp_codes(amps[7], 0.0, 450).0);
        assert_eq!(decode_sample(&out[7..12]).3, amp_codes(amps[8], 0.0, 450).0);
        assert_eq!(
            decode_sample(&out[12..17]).3,
            amp_codes(amps[9], 0.0, 450).0
        );
        // Next call 5 ms later must wait for another 15 ms window
        assert!(!p.build_report(55_000, &mut out));
        set_nx2_mode(0);
    }

    #[test]
    fn idle_one_second_without_push_returns_to_silence() {
        let _g = NX2_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        set_nx2_mode(0);

        let mut p = Pro2Rumble::new(450);
        p.push_half_sample(0, true, 0.4, 80.0, 0.4, 160.0);
        let mut out = [0u8; PRO2_REPORT_SIZE];
        assert!(p.build_report(15_000, &mut out));
        assert!(decode_sample(&out[18..23]).3 > 0);

        // 1 s after last push -> transitions to 3 silent packets, then stops
        for step in 0..3 {
            assert!(p.build_report(1_000_000 + step * 15_000, &mut out));
            for s in [&out[18..23], &out[23..28], &out[28..33]] {
                let (_, ha, _, la) = decode_sample(s);
                assert_eq!((ha, la), (0, 0));
            }
        }
        assert!(!p.build_report(1_045_000, &mut out));
        set_nx2_mode(0);
    }

    #[test]
    fn mode2_and_mode0_amplitude_laws_and_ceiling() {
        let _g = NX2_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        set_nx2_mode(2);
        let mut p2 = Pro2Rumble::new(450);
        p2.push_half_sample(0, false, 0.2, 160.0, 0.1, 320.0);
        p2.push_half_sample(5_000, false, 1.0, 160.0, 5.0, 320.0);
        let mut out = [0u8; PRO2_REPORT_SIZE];
        assert!(p2.build_report(15_000, &mut out));
        let s0 = decode_sample(&out[2..7]);
        let s1 = decode_sample(&out[7..12]);
        assert_eq!((s0.3, s0.1), (200, 100));
        assert!(s1.3 + s1.1 <= 450);

        set_nx2_mode(0);
        let mut p0 = Pro2Rumble::new(450);
        p0.push_half_sample(0, false, 0.2, 160.0, 0.1, 320.0);
        p0.push_half_sample(5_000, false, 1.0, 160.0, 5.0, 320.0);
        assert!(p0.build_report(15_000, &mut out));
        let m0 = decode_sample(&out[2..7]);
        let m1 = decode_sample(&out[7..12]);
        assert_eq!((m0.3, m0.1), (s0.3, s0.1));
        assert_eq!((m1.3, m1.1), (s1.3, s1.1));

        set_nx2_mode(0);
    }
}
