//! Shared xorshift32 PRNG for the DualSense DSP noise/jitter sources.
//! The bit operations must stay exactly as they were in the original per-file
//! copies (`motor.rs`, `speaker.rs`): the golden DualSense waveforms depend on
//! this exact sequence, bit for bit.

/// xorshift32 (shifts 13/17/5); advances `*s` and returns the new state.
#[inline]
pub(crate) fn xorshift32(s: &mut u32) -> u32 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *s = x;
    x
}

/// Uniform in [-1, 1].
#[inline]
pub(crate) fn xorshift_unit(s: &mut u32) -> f32 {
    xorshift32(s) as f32 / 2_147_483_648.0 - 1.0
}
