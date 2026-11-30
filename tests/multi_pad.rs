//! Two pads at once, through the C ABI: independence, two threads, destroy while the other runs.

use renhdrum::{
    renhdrum_dualsense_dsp_create, renhdrum_dualsense_dsp_destroy, renhdrum_dualsense_dsp_fill_f32,
    renhdrum_dualsense_dsp_set_target, renhdrum_engine_create, renhdrum_engine_destroy,
    renhdrum_engine_push_sample, renhdrum_engine_tick, RenHdcEngine,
};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Raw handle that may cross threads (each handle has its own Mutex inside the core).
#[derive(Clone, Copy)]
struct H<T>(*mut T);
unsafe impl<T> Send for H<T> {}

const STEP_US: i64 = 5_000;

/// One push + tick at step `i`; amplitude pattern depends on `seed`.
unsafe fn step(e: *mut RenHdcEngine, i: i64, seed: f32) -> Option<[u8; 10]> {
    let now = i * STEP_US;
    let a = 0.1 + 0.8 * (((i as f32) * 0.37 + seed).sin().abs());
    let f = 160.0 + 40.0 * seed;
    assert_eq!(
        renhdrum_engine_push_sample(e, now, a, f, a * 0.5, f * 2.0, 1.0 - a, f, a * 0.3, f * 2.0),
        0
    );
    let mut out = [0u8; 10];
    (renhdrum_engine_tick(e, now, out.as_mut_ptr()) == 1).then_some(out)
}

#[test]
fn two_engines_are_independent() {
    unsafe {
        // Reference: engine 1 (Bluetooth, Pro) alone.
        let solo = renhdrum_engine_create(true, true);
        assert!(!solo.is_null());
        let reference: Vec<_> = (0..300).map(|i| step(solo, i, 0.0)).collect();
        renhdrum_engine_destroy(solo);

        // Same scenario with engine 2 (USB) fed different samples in between.
        let e1 = renhdrum_engine_create(true, true);
        let e2 = renhdrum_engine_create(false, false);
        assert!(!e1.is_null() && !e2.is_null());
        let mut with_other = Vec::new();
        for i in 0..300 {
            step(e2, i, 2.5);
            with_other.push(step(e1, i, 0.0));
            step(e2, i, 4.0);
        }
        renhdrum_engine_destroy(e1);
        renhdrum_engine_destroy(e2);

        assert!(
            reference.iter().any(|p| p.is_some()),
            "scenario produced no packets"
        );
        assert_eq!(reference, with_other);
    }
}

#[test]
fn two_pads_tick_on_two_threads() {
    let (tx, rx) = mpsc::channel();
    for seed in [0.0f32, 1.7] {
        let tx = tx.clone();
        let e = H(renhdrum_engine_create(true, false));
        let d = H(renhdrum_dualsense_dsp_create(80, false));
        assert!(!e.0.is_null() && !d.0.is_null());
        thread::spawn(move || {
            let (e, d) = (e, d);
            let mut buf = vec![0f32; 4 * 64];
            for i in 0..2000i64 {
                unsafe {
                    step(e.0, i, seed);
                    let a = 0.2 + 0.6 * ((i as f32 * 0.1 + seed).sin().abs());
                    assert_eq!(
                        renhdrum_dualsense_dsp_set_target(
                            d.0, a, 160.0, a, 320.0, a, 160.0, a, 320.0
                        ),
                        0
                    );
                    assert_eq!(
                        renhdrum_dualsense_dsp_fill_f32(d.0, buf.as_mut_ptr(), 64),
                        0
                    );
                }
            }
            unsafe {
                renhdrum_engine_destroy(e.0);
                renhdrum_dualsense_dsp_destroy(d.0);
            }
            tx.send(()).unwrap();
        });
    }
    for _ in 0..2 {
        rx.recv_timeout(Duration::from_secs(10))
            .expect("thread hung or panicked");
    }
}

#[test]
fn destroy_one_while_other_runs() {
    unsafe {
        let a_raw = renhdrum_engine_create(true, true);
        let a = H(a_raw);
        let mut b = renhdrum_engine_create(false, false);
        assert!(!a.0.is_null() && !b.is_null());

        let (tx, rx) = mpsc::channel();
        let t = thread::spawn(move || {
            let a = a;
            let mut packets = 0;
            for i in 0..3000i64 {
                if step(a.0, i, 0.0).is_some() {
                    packets += 1;
                }
                if i % 100 == 0 {
                    thread::sleep(Duration::from_millis(1));
                }
            }
            tx.send(packets).unwrap();
        });

        // Main thread: destroy B mid-run, recreate it, use it.
        for round in 0..5 {
            thread::sleep(Duration::from_millis(5));
            renhdrum_engine_destroy(b);
            b = renhdrum_engine_create(false, false);
            assert!(!b.is_null());
            step(b, round, 1.0);
        }

        let packets = rx
            .recv_timeout(Duration::from_secs(10))
            .expect("engine A hung or panicked");
        t.join().unwrap();
        assert!(packets > 0, "engine A produced no packets");
        renhdrum_engine_destroy(b);
        renhdrum_engine_destroy(a_raw);
    }
}
