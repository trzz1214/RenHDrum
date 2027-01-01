//! DualSense haptics: voice-coil audio for the grips, adaptive triggers, and sounds for the built-in speaker, over USB and Bluetooth.

pub mod bt_haptics;
pub mod game_audio;
pub mod haptics;
pub mod kart_trigger;
mod material;
mod material_clips;
mod motor;
#[cfg(test)]
mod motor_replay;
mod opus_codec;
mod rng;
pub mod settings;
mod speaker;
#[cfg(test)]
mod speaker_replay;
pub mod touch;
#[cfg(test)]
mod tri_replay;
pub mod tri_trigger;
pub mod trigger_director;
pub mod trigger_effect;
pub mod trigger_preset;
pub mod trigger_profile;

pub use bt_haptics::{
    ds5_bt_crc32, DualSenseBtPacker, DS5_BT36_IDLE_BLOCKS, DS5_BT36_REPORT_ID,
    DS5_BT36_REPORT_SIZE, DS5_BT_BUFFER_LENGTH_DEFAULT, DS5_BT_HAPTICS_PERIOD_NS,
    DS5_BT_HAPTICS_REPORT_SIZE,
};
pub use game_audio::{
    route_sound, GameAudioConfig, GameAudioMixer, SoundClass, SoundMode, RENHDRUM_ROUTE_MAIN,
    RENHDRUM_ROUTE_PAD, RENHDRUM_SND_ALERT, RENHDRUM_SND_BOTH, RENHDRUM_SND_DEVICE,
    RENHDRUM_SND_DRIFT, RENHDRUM_SND_ENV, RENHDRUM_SND_HIT, RENHDRUM_SND_INSTRUMENT,
    RENHDRUM_SND_NONE, RENHDRUM_SND_OFF, RENHDRUM_SND_PAD, RENHDRUM_SND_PICKUP, RENHDRUM_SND_RACE,
    RENHDRUM_SND_UI, RENHDRUM_SND_WEAPON, SOUND_CLASS_COUNT,
};
pub use haptics::{
    crisp_side, curve, hd_haptics_speaker_block, hd_haptics_trigger_block, make_side,
    DualSenseHapticsDsp, DualSenseSide, DualSenseVoice, DS5_EFFECTS_STATE_SIZE,
    DUALSENSE_AMPLITUDE_EXPONENT, DUALSENSE_BUFFER_FRAMES, DUALSENSE_CHANNELS,
    DUALSENSE_DEFAULT_HIGH_FREQUENCY, DUALSENSE_DEFAULT_LOW_FREQUENCY, DUALSENSE_LEFT_CHANNEL,
    DUALSENSE_MAX_FREQUENCY, DUALSENSE_MIN_FREQUENCY, DUALSENSE_OUTPUT_CEILING,
    DUALSENSE_RIGHT_CHANNEL, DUALSENSE_SAMPLE_RATE, DUALSENSE_SMOOTHING_MS,
    HD_HAPTICS_SPEAKER_PERCENT,
};
pub use kart_trigger::{KartCmd, KartTrigger};
pub use material::RENHDRUM_MATERIAL_COUNT;
pub use settings::{DualSenseSettings, DualSenseSettingsFull};
pub use touch::{touch_look, Touch, TouchInfo, TouchPair};
pub use tri_trigger::TriTrigger;
pub use trigger_director::TriggerDirector;
pub use trigger_effect::DualSenseTriggerEffect;
pub use trigger_preset::TriggerPreset;
pub use trigger_profile::{
    pack_ds5_effects_state, DualSenseTriggerInput, DualSenseTriggerProfile,
    DualSenseTriggerProfileConfig,
};
