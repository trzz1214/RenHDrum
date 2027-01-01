//! Detectors that watch the game's sample stream for short pulses and dense streams, so the engine can pick a fitting packet and pace.

pub mod click_detector;
pub mod dense;
pub mod short_pulse;

pub use click_detector::{ClickDetectorState, HdClickDetector};
pub use dense::HdDenseDetector;
pub use short_pulse::HdShortPulseCounter;
