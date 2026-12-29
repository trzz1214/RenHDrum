//! Material sounds on the DualSense speaker: off by default and then bit-identical, every recorded take plays in turn at
//! nearly its own pitch, a new sound fades the old one out, game audio wins, no allocation while playing, and the
//! Bluetooth report keeps its size and layout.
use renhdrum::ffi::*;
use renhdrum::options::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ffi::CStr;

struct Counting;
thread_local!(static ALLOCS: Cell<usize> = const { Cell::new(0) });
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
}
#[global_allocator]
static A: Counting = Counting;

const KEY: &CStr = c"dualsense_material_sounds";
const FRAMES: usize = 480;
static PCM: &[u8] = include_bytes!("../src/dualsense/material_sounds.bin");
/// (start, length) of each take, 24 kHz samples; one row per `RENHDRUM_MATERIAL_*`.
#[rustfmt::skip]
const CLIPS: [&[(u32, u32)]; 8] = [
    // metal
    &[(0, 7628), (7628, 14288), (21916, 10073), (31989, 7046), (39035, 7225), (46260, 6732), (52992, 5335), (58327, 9114)],
    // wood
    &[(67441, 3493), (70934, 2873), (73807, 5816), (79623, 3508), (83131, 7070), (90201, 7097)],
    // stone
    &[(97298, 7994), (105292, 7097), (112389, 8095), (120484, 7285), (127769, 8061), (135830, 7135)],
    // sand
    &[(142965, 6984), (149949, 6862), (156811, 7397), (164208, 9543), (173751, 7104), (180855, 7558)],
    // gravel
    &[(188413, 6493), (194906, 6968), (201874, 5432), (207306, 8500), (215806, 6432), (222238, 10022)],
    // grass
    &[(232260, 9712), (241972, 11169), (253141, 21110), (274251, 9129), (283380, 7829), (291209, 7530)],
    // snow
    &[(298739, 8045), (306784, 9954), (316738, 10271), (327009, 7465), (334474, 12242), (346716, 12374)],
    // water
    &[(359090, 17294), (376384, 21730), (398114, 11001), (409115, 24586), (433701, 16908)],
];

struct Pad(*mut RenHdcDualSenseDsp, *mut RenHdcStore);
impl Pad {
    fn new(on: bool, taps: bool) -> Self {
        unsafe {
            let (d, s) = (
                renhdrum_dualsense_dsp_create(100, false),
                renhdrum_store_create(),
            );
            assert_eq!(renhdrum_dualsense_dsp_set_speaker(d, 60), 0);
            if on {
                assert_eq!(renhdrum_store_set(s, KEY.as_ptr(), 1), 0);
            }
            if !taps {
                assert_eq!(
                    renhdrum_store_set(s, c"dualsense_speaker_taps".as_ptr(), 0),
                    0
                );
            }
            assert_eq!(renhdrum_game_audio_sync_store(d, s), 0);
            Pad(d, s)
        }
    }
    fn play(&self, m: i32, level: f32) -> i32 {
        unsafe { renhdrum_dualsense_dsp_play_material(self.0, m, level) }
    }
    fn fill(&self, n: usize) -> Vec<f32> {
        let mut v = vec![0.0f32; n * FRAMES * 4];
        for b in v.chunks_mut(FRAMES * 4) {
            unsafe { renhdrum_dualsense_dsp_fill_f32(self.0, b.as_mut_ptr(), FRAMES) };
        }
        v
    }
    fn rumble(&self, a: f32) {
        unsafe { renhdrum_dualsense_dsp_set_target(self.0, a, 90.0, a, 240.0, a, 90.0, a, 240.0) };
    }
}
impl Drop for Pad {
    fn drop(&mut self) {
        unsafe {
            renhdrum_dualsense_dsp_destroy(self.0);
            renhdrum_store_destroy(self.1);
        }
    }
}

fn channel(v: &[f32], c: usize) -> Vec<f64> {
    v.chunks(4).map(|f| f[c] as f64).collect()
}
/// Energy between two frequencies (Goertzel, one bin every 10 Hz over 0.1 s blocks).
fn band(x: &[f64], lo: usize, hi: usize) -> f64 {
    let mut e = 0.0;
    for block in x.chunks_exact(4800) {
        for k in lo / 10..hi / 10 {
            let c = 2.0 * (2.0 * std::f64::consts::PI * k as f64 / 4800.0).cos();
            let (mut a, mut b) = (0.0, 0.0);
            for v in block {
                let t = v + c * a - b;
                b = a;
                a = t;
            }
            e += a * a + b * b - c * a * b;
        }
    }
    e
}

#[test]
fn off_by_default_and_bit_identical() {
    let (a, b) = (Pad::new(false, true), Pad::new(false, true));
    let mut v = -1;
    unsafe { assert_eq!(renhdrum_store_get(a.1, KEY.as_ptr(), &mut v), 0) };
    assert_eq!(v, 0);
    // Also silent on a DSP whose host never syncs a store.
    unsafe {
        let d = renhdrum_dualsense_dsp_create(100, false);
        assert_eq!(renhdrum_dualsense_dsp_set_speaker(d, 60), 0);
        assert_eq!(renhdrum_dualsense_dsp_play_material(d, 0, 1.0), 0);
        renhdrum_dualsense_dsp_destroy(d);
    }
    for i in 0..20 {
        for p in [&a, &b] {
            p.rumble(if i % 3 == 0 { 0.6 } else { 0.05 });
        }
        assert_eq!(a.play(i % 8, 1.0), 0);
        assert!(a.fill(1) == b.fill(1));
    }
}

#[test]
fn rejects_bad_arguments() {
    let p = Pad::new(true, true);
    unsafe { assert!(renhdrum_dualsense_dsp_play_material(std::ptr::null_mut(), 0, 1.0) < 0) };
    for (m, l) in [(-1, 1.0), (8, 1.0), (0, f32::NAN), (0, f32::INFINITY)] {
        assert!(p.play(m, l) < 0, "{m} {l}");
    }
    assert_eq!(p.play(0, 0.0), 0);
    assert!(p.fill(2).iter().all(|x| *x == 0.0));
    unsafe { renhdrum_dualsense_dsp_set_speaker(p.0, 0) };
    assert_eq!(p.play(0, 1.0), 0);
}

/// Which take of `material` is this (48 kHz) output, and at what pitch? Best match over takes and pitch, first 80 ms.
fn identify(material: usize, out: &[f64]) -> (usize, f64, f64) {
    let mut best = (0, 0.0, -1.0);
    for (n, &(start, len)) in CLIPS[material].iter().enumerate() {
        let clip: Vec<f64> = PCM[start as usize * 2..][..len as usize * 2]
            .chunks_exact(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]) as f64)
            .collect();
        for k in -80..=80 {
            let pitch = 1.0 + k as f64 * 0.0005;
            let (mut xy, mut xx, mut yy) = (0.0, 0.0, 0.0);
            for (i, y) in out.iter().enumerate().take(3840) {
                let p = i as f64 * 0.5 * pitch;
                let (a, f) = (p as usize, p.fract());
                if a + 1 >= clip.len() {
                    break;
                }
                let x = clip[a] * (1.0 - f) + clip[a + 1] * f;
                xy += x * y;
                xx += x * x;
                yy += y * y;
            }
            let c = xy / (xx * yy).sqrt().max(1e-12);
            if c > best.2 {
                best = (n, pitch, c);
            }
        }
    }
    best
}

#[test]
fn every_take_plays_in_turn() {
    for (m, takes) in CLIPS.iter().enumerate() {
        let p = Pad::new(true, false);
        let (mut order, mut pitches) = (Vec::new(), Vec::new());
        for i in 0..takes.len() * 2 {
            assert_eq!(p.play(m as i32, 1.0), 1);
            let v = p.fill(110);
            let s = channel(&v, 1);
            let (n, pitch, c) = identify(m, &s);
            assert!(
                c > 0.85,
                "material {m} play {i}: not one of its takes ({c:.2})"
            );
            let peak = s.iter().fold(0.0f64, |a, x| a.max(x.abs()));
            assert!(
                (0.05..=0.60).contains(&peak),
                "material {m}: peak {peak:.3}"
            );
            assert!(
                channel(&v, 2)
                    .iter()
                    .chain(&channel(&v, 3))
                    .all(|x| *x == 0.0),
                "material {m} leaks into the motors"
            );
            let end = (takes[n].1 as f64 * 2.0 / 0.969) as usize + 48;
            assert!(
                s[end..].iter().all(|x| *x == 0.0),
                "material {m} take {n} does not end"
            );
            // The end of the take is heard too, not cut short.
            let tail = (takes[n].1 as f64 * 2.0 * 0.90) as usize;
            assert!(
                s[tail..].iter().any(|x| *x != 0.0),
                "material {m} take {n} is cut short"
            );
            assert!(
                (0.969..=1.031).contains(&pitch),
                "material {m}: pitch {pitch:.4}"
            );
            assert!(order.last() != Some(&n), "material {m} repeats take {n}");
            order.push(n);
            pitches.push(pitch);
        }
        let mut first = order[..takes.len()].to_vec();
        first.sort_unstable();
        assert!(
            first.iter().copied().eq(0..takes.len()),
            "material {m}: order {order:?}"
        );
        let spread = pitches.iter().fold(0.0f64, |a, x| a.max((x - 1.0).abs()));
        assert!(spread > 0.004, "material {m}: pitch never moves");
    }
}

#[test]
fn level_scales_the_sound() {
    let (a, b) = (Pad::new(true, false), Pad::new(true, false));
    for m in 0..8 {
        assert_eq!((a.play(m, 1.0), b.play(m, 0.5)), (1, 1));
        let (x, y) = (channel(&a.fill(110), 1), channel(&b.fill(110), 1));
        for (x, y) in x.iter().zip(&y) {
            assert!((x * 0.5 - y).abs() < 1e-5, "material {m}: {x} {y}");
        }
    }
}

#[test]
fn a_new_sound_fades_the_old_one() {
    let sum = |x: &[f64]| x.iter().map(|v| v * v).sum::<f64>();
    let (mut before, mut start, mut middle, mut after) = (0.0, 0.0, 0.0, 0.0);
    for m in 0..8 {
        let p = Pad::new(true, false);
        assert_eq!(p.play(m, 1.0), 1);
        let old = channel(&p.fill(3), 1);
        // Next to silent, so what is heard now is only the old sound leaving.
        assert_eq!(p.play(m, 0.0001), 1);
        let s = channel(&p.fill(3), 1);
        before += sum(&old[old.len() - 48..]);
        start += sum(&s[..48]);
        middle += sum(&s[96..144]);
        after += sum(&s[250..298]);
    }
    assert!(
        start > 0.3 * before,
        "the old sound stops dead ({:.3})",
        start / before
    );
    assert!(
        middle > 0.02 * before && middle < 0.8 * before,
        "no 5 ms fade ({:.3})",
        middle / before
    );
    assert!(
        after < 1e-4 * before,
        "the old sound is still there after 5 ms ({:.5})",
        after / before
    );
}

#[test]
fn motors_are_untouched_and_stay_low() {
    let (a, b) = (Pad::new(true, true), Pad::new(false, true));
    let (mut va, mut vb) = (Vec::new(), Vec::new());
    for i in 0..30 {
        a.rumble(0.12);
        b.rumble(0.12);
        if i % 10 == 0 {
            assert_eq!(a.play(i / 10, 1.0), 1);
        }
        va.extend(a.fill(1));
        vb.extend(b.fill(1));
    }
    for c in [2, 3] {
        assert!(channel(&va, c) == channel(&vb, c));
    }
    let m = channel(&va, 2);
    assert!(band(&m[4800..], 20, 350) > 0.95 * band(&m[4800..], 20, 6000));
}

#[test]
fn game_sound_wins() {
    let (a, b) = (Pad::new(true, false), Pad::new(false, false));
    let tone: Vec<f32> = (0..2400).map(|i| 0.4 * (i as f32 * 0.13).sin()).collect();
    assert_eq!(a.play(0, 1.0), 1);
    for p in [&a, &b] {
        let r =
            unsafe { renhdrum_game_audio_push(p.0, 1, 2, tone.as_ptr(), tone.len(), 1, 48_000) };
        assert!(r >= 0, "push {r}");
    }
    assert!(
        a.fill(4) == b.fill(4),
        "a material sound was mixed over a game sound"
    );
    assert_eq!(a.play(1, 1.0), 0);
}

#[test]
fn no_allocation_while_playing() {
    let p = Pad::new(true, true);
    let mut b = vec![0.0f32; FRAMES * 4];
    unsafe { renhdrum_dualsense_dsp_fill_f32(p.0, b.as_mut_ptr(), FRAMES) };
    let before = ALLOCS.with(Cell::get);
    for i in 0..80 {
        if i % 10 == 0 {
            p.play(i / 10, 1.0);
        }
        unsafe { renhdrum_dualsense_dsp_fill_f32(p.0, b.as_mut_ptr(), FRAMES) };
    }
    assert_eq!(ALLOCS.with(Cell::get), before);
}

#[test]
fn bluetooth_report_layout() {
    let run = |on: bool| {
        let p = Pad::new(on, false);
        let mut with_audio = 0;
        for i in 0..40 {
            if i == 5 {
                assert_eq!(p.play(0, 1.0), on as i32);
            }
            let mut r = [0xEEu8; 398 + 8];
            assert!(
                unsafe {
                    renhdrum_dualsense_dsp_build_bt36_report(
                        p.0,
                        std::ptr::null(),
                        0,
                        r.as_mut_ptr(),
                    )
                } >= 0
            );
            assert!(r[398..].iter().all(|x| *x == 0xEE), "wrote past 398 bytes");
            assert!(r[0] == 0x36 || r[0] == 0xEE);
            if r[142] == 0x93 {
                with_audio += 1;
                assert_eq!((r[143], r[13 + 7]), (200, 0x38));
            }
        }
        with_audio
    };
    assert_eq!(run(false), 0);
    let n = run(true);
    assert!((20..=35).contains(&n), "{n} reports carried the sound");
}
