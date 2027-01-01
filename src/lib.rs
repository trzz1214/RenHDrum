//! Feel Nintendo Switch HD Rumble on the controller you already have.
//!
//! Switch games don't just say "vibrate". They send a low note and a high note for each hand.
//! RenHDrum translates those notes for the motors inside a DualSense, a Switch Pro Controller,
//! an Xbox pad and others. It is made for emulators and PC ports.
//!
//! RenHDrum does not open the controller. You pass in what the game sent, and it returns the packet,
//! audio or motor levels to send with your own USB, Bluetooth or SDL code.
//!
//! # Quick start
//!
//! Add it to `Cargo.toml` (building needs a C compiler, for the bundled Opus encoder):
//!
//! ```toml
//! [dependencies]
//! renhdrum = "0.9"
//! ```
//!
//! If your project already links its own libopus, disable the default `bundled-opus` feature
//! (`default-features = false`). The final program must link libopus with the four encoder
//! symbols listed in the Rust host guide.
//!
//! Push what the game sends, then call `tick` on your timer. Times are in microseconds.
//!
//! ```
//! use renhdrum::NintendoHdEngine;
//!
//! // USB, Switch Pro Controller
//! let mut pad = NintendoHdEngine::new(false, true);
//! let now_us = 1_000_000;
//!
//! // Strength (0.0 to 1.0), pitch (Hz): low note, then high note.
//! // First line: left hand. Second line: right hand.
//! pad.push_sample(
//!     now_us,
//!     0.5, 160.0, 0.5, 320.0,
//!     0.5, 160.0, 0.5, 320.0,
//! );
//!
//! let mut packet = [0u8; 10];
//! if pad.tick(now_us, &mut packet) {
//!     // Send `packet` to the controller.
//! }
//! # assert!(packet.iter().any(|b| *b != 0));
//! ```
//!
//! ## DualSense
//!
//! A DualSense plays rumble as sound: 4-channel, 48 kHz audio.
//!
//! ```
//! use renhdrum::DualSenseHapticsDsp;
//!
//! // Volume in percent, crisp notes on.
//! let mut dsp = DualSenseHapticsDsp::new(100, true);
//! dsp.set_target(0.5, 160.0, 0.5, 320.0, 0.5, 160.0, 0.5, 320.0);
//!
//! // 256 frames of 4 interleaved channels.
//! let mut frames = [0.0f32; 256 * 4];
//! dsp.fill_interleaved_f32(&mut frames);
//! # assert!(frames.iter().any(|s| *s != 0.0));
//! ```
//!
//! ## Xbox
//!
//! ```
//! use renhdrum::{XboxRumbleMapper, XboxRumbleTuning};
//!
//! // USB
//! let mut pad = XboxRumbleMapper::new(false, XboxRumbleTuning::default());
//! let now_us = 1_000_000;
//! pad.push_half_sample(now_us, false, 0.5, 160.0, 0.5, 320.0); // left hand
//! pad.push_half_sample(now_us, true, 0.5, 160.0, 0.5, 320.0); // right hand
//!
//! if let Some([left_grip, right_grip, left_trigger, right_trigger]) = pad.tick(now_us) {
//!     // Send the four motor levels.
//! #   let _ = (left_grip, right_grip, left_trigger, right_trigger);
//! }
//! ```
//!
//! # Where to look
//!
//! | I want to… | Go to |
//! |---|---|
//! | Drive a Switch Pro Controller or Joy-Con | [`NintendoHdEngine`], [`encoding`] |
//! | Drive a DualSense: grips, triggers, speaker | [`DualSenseHapticsDsp`], [`dualsense`] |
//! | Drive an Xbox or other two-motor pad | [`XboxRumbleMapper`], [`xbox`] |
//! | Drive a Switch 2 Pro Controller or Joy-Con 2 | [`nintendo2`] |
//! | Drive a Steam Controller or Steam Deck | [`valve`] |
//! | Drive a Flydigi Apex 5 | [`flydigi`] |
//! | Find out which controller is plugged in | [`device`] |
//! | Add my own effects, such as wind or a heartbeat | [`fx`] |
//! | Show a rumble settings page | [`options`] |
//! | Use it from C, C++ or C# | [`ffi`] |
//!
//! # Supported controllers
//!
//! | Controller | Status |
//! |---|---|
//! | DualSense, DualSense Edge | Supported |
//! | Switch Pro Controller | Supported |
//! | Xbox One, Xbox Series | Supported |
//! | Joy-Con, Switch 2 Pro Controller, Joy-Con 2 | Experimental |
//! | DualShock 4, Xbox 360 and other XInput pads | Experimental |
//! | Steam Controller (2026), Steam Deck, Flydigi Apex 5 | Experimental |
//!
//! "Supported" means tuned by hand on the real controller. "Experimental" means built from protocol
//! documentation, shared measurements and automated tests.
//!
//! # More
//!
//! - [Integration guides](https://github.com/trzz1214/RenHDrum/blob/main/docs/integration/README.md)
//! - [Rust host guide](https://github.com/trzz1214/RenHDrum/blob/main/docs/integration/rust-host.md)
//! - [Research and measurements](https://github.com/trzz1214/RenHDrum/blob/main/docs/research/README.md)
//! - [Changelog](https://github.com/trzz1214/RenHDrum/blob/main/CHANGELOG.md)
//! - [Website](https://ryuhdr.threedola.workers.dev)

#![doc(html_logo_url = "https://ryuhdr.threedola.workers.dev/favicon.svg")]
#![doc(html_favicon_url = "https://ryuhdr.threedola.workers.dev/favicon.svg")]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod audio;
pub mod backend;
pub mod demo;
pub mod detectors;
pub mod device;
pub mod dualsense;
pub mod encoding;
pub mod ffi;
pub mod flydigi;
pub mod fx;
pub mod ipc;
pub mod nintendo2;
pub mod nx2;
pub mod options;
pub mod planner;
pub mod play_report;
pub mod preset;
pub mod report;
pub mod settings;
pub mod status;
pub mod test_meter;
pub mod test_pattern;
pub mod trace;
pub mod valve;
pub mod xbox;

pub use audio::{BarsError, SoundTable};
pub use backend::{HdSample, NintendoHdEngine};
pub use dualsense::{
    pack_ds5_effects_state, route_sound, DualSenseHapticsDsp, DualSenseSettings,
    DualSenseSettingsFull, DualSenseSide, DualSenseTriggerEffect, DualSenseTriggerInput,
    DualSenseTriggerProfile, DualSenseTriggerProfileConfig, DualSenseVoice, GameAudioConfig,
    GameAudioMixer, SoundClass, SoundMode, TriggerDirector,
};
// Listed on the `dualsense` page only, to keep the front page of the docs short.
#[doc(hidden)]
pub use dualsense::{
    RENHDRUM_ROUTE_MAIN, RENHDRUM_ROUTE_PAD, RENHDRUM_SND_ALERT, RENHDRUM_SND_BOTH,
    RENHDRUM_SND_DEVICE, RENHDRUM_SND_DRIFT, RENHDRUM_SND_ENV, RENHDRUM_SND_HIT,
    RENHDRUM_SND_INSTRUMENT, RENHDRUM_SND_NONE, RENHDRUM_SND_OFF, RENHDRUM_SND_PAD,
    RENHDRUM_SND_PICKUP, RENHDRUM_SND_RACE, RENHDRUM_SND_UI, RENHDRUM_SND_WEAPON,
};

pub use detectors::{ClickDetectorState, HdClickDetector, HdDenseDetector, HdShortPulseCounter};
pub use encoding::amfm::HdAmFmEncoding;
pub use encoding::click::{HdClickEncoding, HdClickKind, HdClickSide};
pub use encoding::crisp_notes::{HdCrispNotes, HdSideSample};
pub use encoding::standard::{
    hd_amp_index, hd_encode_packet, hd_encode_side, hd_is_neutral, hd_is_silent_packet,
    hd_is_small_change, HdBtLevel, HD_AMP_THRESHOLDS, HD_BT_LEVELS,
};
pub use ffi::*;
pub use options::*;
pub use planner::{
    am_fm_measure_changes_amplitude, am_fm_measure_codes, format_steps, hd_am_fm_measure_segments,
    AmFmSegment, HdAmFmFallbackKind, HdAmFmPlanner, HdAmFmSideKind,
};
#[doc(hidden)]
pub use planner::{
    AM_FM_AMPLITUDE, AM_FM_MEASURE_LOW_CODES, AM_FM_MEASURE_MARKER_MS, AM_FM_MEASURE_PHASE_SLOTS,
    AM_FM_MEASURE_SEGMENT_MS, AM_FM_MEASURE_WEAK, AM_FM_PACKET_MS,
};
pub use preset::{HdRumblePreset, HdRumblePresetKind};
pub use settings::{HdRumbleSettings, RumbleConfigController};
pub use status::{
    DualSenseHapticsStatus, Entry, LinkCounters, PlayerIndex, RumbleBackendKind, RumbleStatus,
    RumbleTransport, SyncCounters,
};
pub use xbox::{XboxRumbleMapper, XboxRumbleTuning};
