//! Settings table + value store. Hosts draw their settings page from `renhdrum_options`
//! and keep values in a `RenHdcStore`; `renhdrum_store_to_config` turns them into `RenHdcConfig`.
//! `RenHdcConfig` (48 bytes, IPC) is unchanged.
#![allow(clippy::missing_safety_doc)]

use std::ffi::CStr;
use std::os::raw::c_char;

use crate::ffi::{
    RenHdcConfig, RENHDRUM_ERR_INTERNAL, RENHDRUM_ERR_INVALID_ARG, RENHDRUM_ERR_NULL_PTR,
    RENHDRUM_OK,
};
use crate::preset::{HdRumblePreset, HdRumblePresetKind};
use crate::settings::RumbleConfigController;

/// Only meaningful when the host has a game-state layer (it knows what the player is doing).
/// Hosts without one hide the row.
pub const RENHDRUM_OPT_NEEDS_GAME_LAYER: u32 = 1;
/// Only meaningful when the host can feed per-sound game audio to the controller speaker.
/// Hosts without that hook hide the row.
pub const RENHDRUM_OPT_NEEDS_GAME_AUDIO: u32 = 2;
/// Legacy option kept in the table for older hosts and saved files; new hosts hide it.
pub const RENHDRUM_OPT_LEGACY: u32 = 4;

#[repr(C)]
pub struct RenHdcOption {
    pub key: *const c_char,
    pub label: *const c_char,
    pub help: *const c_char,
    pub choices: *const c_char,
    /// 0 BOOL, 1 PERCENT/INT, 2 CHOICE (value = index into `choices`)
    pub kind: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub def: i32,
    /// bit: 1 Switch, 2 DualSense, 4 Xbox, 8 Steam, 16 DualShock 4, 32 Flydigi
    pub devices: u32,
    /// 0 Basic, 1 Advanced
    pub tier: i32,
    /// 0 any link, 1 USB only, 2 Bluetooth only
    pub link: i32,
    /// row index that must be non-zero for this row to matter, -1 = none
    pub requires: i32,
    /// bitmask of `RENHDRUM_OPT_*` flags
    pub flags: u32,
}

// Only ever points at 'static NUL-terminated literals.
unsafe impl Sync for RenHdcOption {}

macro_rules! s {
    ($s:expr) => {
        concat!($s, "\0").as_ptr() as *const c_char
    };
}

macro_rules! opt {
    ($key:expr, $label:expr, $help:expr, $choices:expr, $kind:expr, $min:expr, $max:expr, $step:expr,
     $def:expr, $dev:expr, $tier:expr, $link:expr, $req:expr, $flags:expr) => {
        RenHdcOption {
            key: s!($key),
            label: s!($label),
            help: s!($help),
            choices: s!($choices),
            kind: $kind,
            min: $min,
            max: $max,
            step: $step,
            def: $def,
            devices: $dev,
            tier: $tier,
            link: $link,
            requires: $req,
            flags: $flags,
        }
    };
}

const BOOL: i32 = 0;
const INT: i32 = 1;
const CHOICE: i32 = 2;
const SW: u32 = 1;
const DS: u32 = 2;
const XB: u32 = 4;
const DS4: u32 = 16;
const FLY: u32 = 32;
const ALL: u32 = 15 | DS4 | FLY;

/// `usb_interval_ms` is a CHOICE: value = index into this list.
const USB_INTERVALS_MS: [i32; 4] = [10, 15, 20, 30];

// Row indexes the table refers to (`requires`) and the code below reads by position.
const I_ENABLE: usize = 0;
const I_BT_MODE: usize = 1;
const I_DS_HAPTICS: usize = 2;
const I_DS_HD: usize = 3;
#[cfg(test)]
const I_DS_TRIGGERS: usize = 4;
const I_DS_VOLUME: usize = 5;
pub(crate) const I_GAIN: usize = 7;
pub(crate) const I_LOW_BOOST: usize = 8;
const I_NO_QUEUE: usize = 9;
const I_ENVELOPE: usize = 10;
const I_FREQ_PACKET: usize = 11;
const I_FREQ_BOTH: usize = 12;
const I_CRISP: usize = 13;
const I_USB_INTERVAL: usize = 14;
const I_USB_AUTO_SLOW: usize = 15;
const I_BT_AFTER_INPUT: usize = 16;
const I_BT_CRISP: usize = 17;
const I_DS_CRISP: usize = 18;
pub(crate) const I_XBOX_STRENGTH: usize = 20;
pub(crate) const I_XBOX_DETAIL: usize = 21;
pub(crate) const I_XBOX_ACCENTS: usize = 22;
pub(crate) const I_XBOX_TRIGGER_MIX: usize = 23;
const I_DS_GAME_SOUNDS: usize = 24;
const I_DS_GAME_SOUNDS_VOLUME: usize = 25;
const I_DS_GAME_SOUNDS_PRESET: usize = 26;
const I_DS_SND_DEVICE: usize = 27;
const I_DS_SND_DRIFT: usize = 36;
/// Appended last so older row indexes stay put. CHOICE 0..=3 = 25 / 50 / 75 / 100 %.
#[cfg(test)]
const I_DS_TRIGGER_STRENGTH: usize = 37;
/// DualShock 4 rows, appended after the trigger strength.
#[cfg(test)]
const I_DS4_ENABLED: usize = 38;
/// Xbox LT/RT trigger rumble toggle, appended last so older row indexes stay put.
pub(crate) const I_XBOX_TRIGGER_RUMBLE: usize = 40;
/// Xbox DualSense-style vibration-reactive trigger kicks toggle (independent of `xbox_trigger_rumble`).
#[cfg(test)]
const I_XBOX_REACTIVE_TRIGGERS: usize = 41;
/// DualSense synthesized speaker taps inferred from rumble (requires `dualsense_hd_haptics`).
pub(crate) const I_DS_SPEAKER_TAPS: usize = 42;
/// DualSense speaker taps volume 0..=100 (default 60 = earlier level, requires `dualsense_speaker_taps`).
pub(crate) const I_DS_SPEAKER_TAPS_VOLUME: usize = 43;
/// Experimental material sounds on the DualSense speaker, off by default (requires `dualsense_hd_haptics`).
pub(crate) const I_DS_MATERIAL_SOUNDS: usize = 44;
/// Flydigi Apex 5 force-trigger mode, appended last so older row indexes stay put.
#[cfg(test)]
const I_FLYDIGI_TRIGGERS: usize = 46;
/// Shared trigger strength (0..=125 %, step 25, 0 = Off), appended at the end.
#[cfg(test)]
const I_TRIGGER_STRENGTH: usize = 47;
/// Shared trigger sensitivity (0 = Low, 1 = Normal, 2 = High), appended at the end.
#[cfg(test)]
const I_TRIGGER_SENSITIVITY: usize = 48;

const GAME_SOUND_PRESET_MINIMAL: [i32; 10] = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0];
const GAME_SOUND_PRESET_STANDARD: [i32; 10] = [1, 2, 2, 2, 2, 1, 0, 2, 2, 2];
const GAME_SOUND_PRESET_EXTENDED: [i32; 10] = [1, 2, 2, 2, 2, 1, 2, 2, 2, 2];

static OPTIONS: [RenHdcOption; 49] = [
    opt!("enable_hd_rumble", "HD Rumble", "Plays the game's HD Rumble in full detail. Off: the standard rumble.", "", BOOL, 0, 1, 1, 1, ALL, 0, 0, -1, 0),
    opt!("switch_bt_mode", "Bluetooth mode", "Detailed (5 ms): every detail, like wired. Compatible: works on every Bluetooth adapter; used automatically when Detailed cannot run.", "Detailed (5 ms)|Compatible", CHOICE, 0, 1, 1, 0, SW, 0, 2, -1, 0),
    opt!("dualsense_haptics", "Haptics", "Rumble through the two haptic voice coils. Off: the standard rumble.", "", BOOL, 0, 1, 1, 1, DS, 0, 0, -1, 0),
    opt!("dualsense_hd_haptics", "HD Haptics+", "HD Rumble upgraded for DualSense: the controller speaker and the L2/R2 triggers react to the rumble, plus HD Triggers in games that support it. Off = standard HD Rumble.", "", BOOL, 0, 1, 1, 1, DS, 0, 0, 2, 0),
    opt!("dualsense_hd_triggers", "HD Triggers", "The L2/R2 triggers follow what you do in the game: drawing a bow, aiming, driving. Off = the triggers react to the rumble only.", "", BOOL, 0, 1, 1, 1, DS, 0, 0, 3, RENHDRUM_OPT_NEEDS_GAME_LAYER),
    opt!("dualsense_volume", "Strength", "Lower it if the rumble feels too strong.", "", INT, 10, 100, 5, RumbleConfigController::DEFAULT_DUALSENSE_HAPTICS_VOLUME, DS, 0, 0, 2, 0),
    opt!("xbox_enabled", "HD Rumble on Xbox", "The game's HD Rumble translated for the Xbox motors. Off: the standard rumble.", "", BOOL, 0, 1, 1, 1, XB, 0, 0, -1, 0),
    opt!("gain", "Intensity", "Overall rumble strength.", "", INT, 25, 1000, 5, 100, ALL, 1, 0, -1, 0),
    opt!("low_boost", "Lift weak rumble", "Makes faint rumble easier to feel.", "", INT, 0, 100, 5, 0, ALL, 1, 0, -1, 0),
    opt!("usb_no_queue", "Send rumble without queuing", "", "", BOOL, 0, 1, 1, 1, SW, 1, 1, -1, 0),
    opt!("envelope_5ms", "Detailed 5 ms rumble", "", "", BOOL, 0, 1, 1, 1, SW, 1, 1, -1, 0),
    opt!("frequency_in_packet", "Accurate pitch, low band", "", "", BOOL, 0, 1, 1, 1, SW, 1, 1, -1, 0),
    opt!("frequency_both_bands", "Accurate pitch, both bands", "", "", BOOL, 0, 1, 1, 1, SW, 1, 1, -1, 0),
    opt!("crisp_notes", "Accent each note", "", "", BOOL, 0, 1, 1, 1, SW, 1, 1, -1, 0),
    opt!("usb_interval_ms", "Send interval (when detailed rumble is off)", "Used only while Detailed 5 ms rumble is off.", "10 ms|15 ms|20 ms|30 ms", CHOICE, 0, 3, 1, 1, SW, 1, 1, -1, 0),
    opt!("usb_auto_slow", "Slow down during heavy rumble", "", "", BOOL, 0, 1, 1, 1, SW, 1, 1, -1, 0),
    opt!("bt_after_input", "Send rumble between button reads", "", "", BOOL, 0, 1, 1, 1, SW, 1, 2, -1, 0),
    opt!("bt_crisp_notes", "Accent each note", "", "", BOOL, 0, 1, 1, 1, SW, 1, 2, -1, 0),
    opt!("dualsense_crisp_notes", "Accent each note", "", "", BOOL, 0, 1, 1, 1, DS, 1, 0, -1, 0),
    opt!("xbox_mode", "Mode", "", "RenHDrum|Direct", CHOICE, 0, 1, 1, 0, XB, 1, 0, -1, 0),
    opt!("xbox_strength", "Motor strength", "100% = as the game sends it. Raise it if the rumble feels weak.", "", INT, 0, 1000, 10, 100, XB, 1, 0, 6, 0),
    opt!("xbox_detail", "Detail on main motor", "", "", INT, 0, 100, 5, 50, XB, 1, 0, 19, 0),
    opt!("xbox_accents", "Hit accents", "", "", INT, 0, 100, 5, 50, XB, 1, 0, 19, 0),
    opt!("xbox_trigger_mix", "Trigger rumble strength", "", "", INT, 0, 100, 5, 20, XB, 1, 0, 19, 0),
    opt!("dualsense_game_sounds", "Game sounds on the controller", "Plays selected game sound effects through the DualSense speaker.", "", BOOL, 0, 1, 1, 1, DS, 0, 0, 3, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_game_sounds_volume", "Controller speaker volume", "Volume of game sounds on the controller speaker (100 % is half the earlier full level).", "", INT, 0, 200, 10, 100, DS, 0, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_game_sounds_preset", "Controller speaker preset", "Minimal: device and alerts only. Standard: balanced mix. Extended: includes environment.", "Minimal|Standard|Extended", CHOICE, 0, 2, 1, 1, DS, 0, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_device", "Speaker: device / radio", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 1, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_weapon", "Speaker: weapon mechanics", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_hit", "Speaker: block / parry / hit", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_pickup", "Speaker: item pickup", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_ui", "Speaker: menu / HUD", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_alert", "Speaker: alerts", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 1, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_env", "Speaker: rain / environment", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 0, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_instrument", "Speaker: instruments", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_race", "Speaker: race countdown / lap", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_snd_drift", "Speaker: drift / rail / wall", "", "Off|Controller only|Both", CHOICE, 0, 2, 1, 2, DS, 1, 0, 24, RENHDRUM_OPT_NEEDS_GAME_AUDIO),
    opt!("dualsense_trigger_strength", "Trigger strength", "How hard the L2/R2 trigger effects push back. Lower it if they feel too stiff. Timing and positions do not change.", "25%|50%|75%|100%", CHOICE, 0, 3, 1, 3, DS, 0, 0, 4, RENHDRUM_OPT_NEEDS_GAME_LAYER | RENHDRUM_OPT_LEGACY),
    opt!("ds4_enabled", "HD Rumble on DualShock 4", "The game's HD Rumble translated for the two DualShock 4 motors. Off: the standard rumble.", "", BOOL, 0, 1, 1, 1, DS4, 0, 0, -1, 0),
    opt!("ds4_strength", "Motor strength", "100% = as the game sends it. Raise it if the rumble feels weak.", "", INT, 0, 200, 10, 100, DS4, 1, 0, 38, 0),
    opt!("xbox_trigger_rumble", "Trigger rumble", "Plays the game's rumble on the LT/RT trigger motors too. Off: the two grip motors play all of it. Reactive triggers stay as set.", "", BOOL, 0, 1, 1, 0, XB, 0, 0, 6, 0),
    opt!("xbox_reactive_triggers", "Reactive triggers", "LT/RT triggers pulse in sync with game rumble while held (like DualSense HD Haptics+). Works with Trigger rumble on or off.", "", BOOL, 0, 1, 1, 1, XB, 0, 0, 6, 0),
    opt!("dualsense_speaker_taps", "Speaker taps", "Short click sounds on the controller speaker inferred from rumble. Off: plays real game audio only; triggers stay on.", "", BOOL, 0, 1, 1, 1, DS, 0, 0, 3, 0),
    opt!("dualsense_speaker_taps_volume", "Speaker taps volume", "Volume of the short click sounds on the controller speaker inferred from rumble (0 = off, 60 = earlier level, 100 = loudest).", "", INT, 0, 100, 10, 60, DS, 0, 0, 42, 0),
    opt!("dualsense_material_sounds", "Material sounds (experimental)", "Short recorded sounds on the controller speaker for the surface you touch: metal, wood, stone, sand, gravel, grass, snow, water. Game sounds always win.", "", BOOL, 0, 1, 1, 0, DS, 1, 0, 3, RENHDRUM_OPT_NEEDS_GAME_LAYER),
    opt!("steam_pad_tones", "Trackpad tones (experimental)", "Steam Deck: trackpad tones replace the normal rumble. Steam Controller (2026): tones on the trackpads on top of the grip rumble.", "", BOOL, 0, 1, 1, 0, 8, 1, 0, -1, 0),
    opt!("flydigi_triggers", "Flydigi triggers", "How LT and RT push back. Rumble only: short kicks from the vibration. Light to Strong: they also follow the item in hand.", "Off|Rumble only|Light|Medium|Strong", CHOICE, 0, 4, 1, 4, FLY, 0, 0, -1, RENHDRUM_OPT_NEEDS_GAME_LAYER | RENHDRUM_OPT_LEGACY),
    opt!("trigger_strength", "Trigger strength", "How hard L2 and R2 push back while you hold them. 0 turns it off.", "", INT, 0, 125, 25, 100, DS | XB | FLY, 0, 0, -1, 0),
    opt!("trigger_sensitivity", "Trigger sensitivity", "How hard a hit must be before the trigger reacts. High can kick when you do not expect it.", "Low|Normal|High", CHOICE, 0, 2, 1, 1, DS | XB | FLY, 1, 0, 47, 0),
];

pub struct RenHdcStore {
    values: [i32; OPTIONS.len()],
}

fn index_of(k: &str) -> Option<usize> {
    OPTIONS
        .iter()
        .position(|o| unsafe { CStr::from_ptr(o.key) }.to_str() == Ok(k))
}

fn find(key: *const c_char) -> Option<usize> {
    if key.is_null() {
        return None;
    }
    index_of(unsafe { CStr::from_ptr(key) }.to_str().ok()?)
}

impl RenHdcStore {
    /// Value by constant row index into `OPTIONS`.
    pub(crate) fn at(&self, idx: usize) -> i32 {
        self.values[idx]
    }

    /// Intensity (`gain`), then a power curve lifting weak rumble (`low_boost`): exponent 1.0 at 0
    /// down to 0.4 at 100. Below a small knee the curve turns quadratic so near-silent values between
    /// hits do not become a constant buzz. Same formula as lichii `ShapeAmplitude`.
    pub(crate) fn shape_amplitude(&self, amplitude: f32) -> f32 {
        if !amplitude.is_finite() || amplitude <= 0.0 {
            return 0.0;
        }
        let gain = self.at(I_GAIN) as f32;
        let boost = self.at(I_LOW_BOOST);
        let x = (amplitude * gain / 100.0).min(1.0);
        if x <= 0.0 || boost <= 0 {
            return x;
        }
        let exponent = 1.0 - 0.006 * boost as f32;
        const KNEE: f32 = 0.02;
        if x < KNEE {
            let r = x / KNEE;
            return KNEE.powf(exponent) * r * r;
        }
        x.powf(exponent)
    }

    pub(crate) fn game_audio_config(&self) -> crate::dualsense::GameAudioConfig {
        use crate::dualsense::{SoundMode, SOUND_CLASS_COUNT};
        let mut modes = [SoundMode::Off; SOUND_CLASS_COUNT];
        for (idx, m) in modes.iter_mut().enumerate() {
            *m = SoundMode::from_i32(self.values[I_DS_SND_DEVICE + idx]);
        }
        crate::dualsense::GameAudioConfig {
            enabled: self.values[I_ENABLE] != 0
                && self.values[I_DS_HAPTICS] != 0
                && self.values[I_DS_HD] != 0
                && self.values[I_DS_GAME_SOUNDS] != 0,
            volume_percent: self.values[I_DS_GAME_SOUNDS_VOLUME].clamp(0, 200),
            modes,
        }
    }

    pub(crate) fn speaker_taps_enabled(&self) -> bool {
        self.values[I_DS_SPEAKER_TAPS] != 0
    }

    pub(crate) fn material_sounds_enabled(&self) -> bool {
        self.values[I_DS_MATERIAL_SOUNDS] != 0
    }

    pub(crate) fn speaker_taps_volume(&self) -> i32 {
        self.values[I_DS_SPEAKER_TAPS_VOLUME].clamp(0, 100)
    }

    pub(crate) fn route_for_class(&self, cls: i32) -> (bool, crate::dualsense::SoundMode) {
        let cfg = self.game_audio_config();
        let pad_ok = cfg.enabled && cfg.volume_percent > 0;
        (pad_ok, cfg.mode_for(cls))
    }

    fn new() -> Self {
        let mut values = [0; OPTIONS.len()];
        for (v, o) in values.iter_mut().zip(OPTIONS.iter()) {
            *v = o.def;
        }
        Self { values }
    }

    fn is_recommended(&self) -> bool {
        self.values
            .iter()
            .zip(OPTIONS.iter())
            .all(|(v, o)| *v == o.def)
            && HdRumblePreset::detect(&RumbleConfigController::from(&self.to_config()))
                == HdRumblePresetKind::Standard
    }

    fn to_config(&self) -> RenHdcConfig {
        // Fields the core manages itself keep the Standard preset values.
        let mut c = RumbleConfigController::default();
        HdRumblePreset::apply(HdRumblePresetKind::Standard, &mut c);
        let v = |i: usize| self.values[i];
        let b = |i: usize| self.values[i] != 0;
        c.enable_hd_rumble = b(I_ENABLE);
        c.hd_rumble_bluetooth_level = 4;
        c.hd_rumble_experimental_bt_fast = v(I_BT_MODE) == 0;
        c.enable_dualsense_haptics = b(I_DS_HAPTICS);
        c.dualsense_hd_haptics_off = !b(I_DS_HD);
        c.dualsense_haptics_volume = v(I_DS_VOLUME);
        c.hd_rumble_experimental_usb_no_queue = b(I_NO_QUEUE);
        c.hd_rumble_experimental_envelope_5ms = b(I_ENVELOPE);
        c.hd_rumble_experimental_frequency_in_packet = b(I_FREQ_PACKET);
        c.hd_rumble_experimental_frequency_both_bands = b(I_FREQ_BOTH);
        c.hd_rumble_experimental_crisp_notes = b(I_CRISP);
        c.hd_rumble_usb_interval_ms = USB_INTERVALS_MS
            [v(I_USB_INTERVAL).clamp(0, (USB_INTERVALS_MS.len() - 1) as i32) as usize];
        c.hd_rumble_usb_auto_slow = b(I_USB_AUTO_SLOW);
        c.hd_rumble_experimental_bt_after_input = b(I_BT_AFTER_INPUT);
        c.hd_rumble_experimental_bt_crisp_notes = b(I_BT_CRISP);
        c.dualsense_crisp_notes = b(I_DS_CRISP);
        c.xbox_trigger_rumble_off = !b(I_XBOX_TRIGGER_RUMBLE);
        RenHdcConfig::from(&c)
    }
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_options(
    out_count: *mut i32,
    out_stride: *mut i32,
) -> *const RenHdcOption {
    crate::ffi::ffi_guard(std::ptr::null(), || {
        if !out_count.is_null() {
            *out_count = OPTIONS.len() as i32;
        }
        if !out_stride.is_null() {
            *out_stride = std::mem::size_of::<RenHdcOption>() as i32;
        }
        OPTIONS.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn renhdrum_store_create() -> *mut RenHdcStore {
    crate::ffi::ffi_guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(RenHdcStore::new()))
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_destroy(s: *mut RenHdcStore) {
    crate::ffi::ffi_guard((), || {
        if !s.is_null() {
            drop(Box::from_raw(s));
        }
    });
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_get(
    s: *const RenHdcStore,
    key: *const c_char,
    out: *mut i32,
) -> i32 {
    crate::ffi::ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if s.is_null() || key.is_null() || out.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match find(key) {
            Some(i) => {
                *out = (*s).values[i];
                RENHDRUM_OK
            }
            None => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_set(
    s: *mut RenHdcStore,
    key: *const c_char,
    value: i32,
) -> i32 {
    crate::ffi::ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if s.is_null() || key.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        match find(key) {
            Some(i) => {
                let store = &mut *s;
                let clamped = value.clamp(OPTIONS[i].min, OPTIONS[i].max);
                store.values[i] = clamped;
                if i == I_DS_GAME_SOUNDS_PRESET {
                    let row_vals = match clamped {
                        0 => GAME_SOUND_PRESET_MINIMAL,
                        2 => GAME_SOUND_PRESET_EXTENDED,
                        _ => GAME_SOUND_PRESET_STANDARD,
                    };
                    store.values[I_DS_SND_DEVICE..=I_DS_SND_DRIFT].copy_from_slice(&row_vals);
                }
                RENHDRUM_OK
            }
            None => RENHDRUM_ERR_INVALID_ARG,
        }
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_reset(s: *mut RenHdcStore) -> i32 {
    crate::ffi::ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if s.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        *s = RenHdcStore::new();
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_is_recommended(
    s: *const RenHdcStore,
    out: *mut bool,
) -> i32 {
    crate::ffi::ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if s.is_null() || out.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        *out = (*s).is_recommended();
        RENHDRUM_OK
    })
}

#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_to_config(
    s: *const RenHdcStore,
    out: *mut RenHdcConfig,
) -> i32 {
    crate::ffi::ffi_guard(RENHDRUM_ERR_INTERNAL, || {
        if s.is_null() || out.is_null() {
            return RENHDRUM_ERR_NULL_PTR;
        }
        *out = (*s).to_config();
        RENHDRUM_OK
    })
}

/// Amplitude shaping via `RenHdcStore::shape_amplitude`; a NULL store passes the amplitude
/// through unchanged (after the non-positive / non-finite guard).
#[no_mangle]
pub unsafe extern "C" fn renhdrum_store_shape_amplitude(
    s: *const RenHdcStore,
    amplitude: f32,
) -> f32 {
    crate::ffi::ffi_guard(0.0, || {
        if !amplitude.is_finite() || amplitude <= 0.0 {
            return 0.0;
        }
        if s.is_null() {
            return amplitude;
        }
        (*s).shape_amplitude(amplitude)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    fn key(o: &RenHdcOption) -> String {
        unsafe { CStr::from_ptr(o.key) }
            .to_str()
            .unwrap()
            .to_string()
    }

    fn set(s: *mut RenHdcStore, k: &str, v: i32) -> i32 {
        let k = CString::new(k).unwrap();
        unsafe { renhdrum_store_set(s, k.as_ptr(), v) }
    }

    fn get(s: *const RenHdcStore, k: &str) -> i32 {
        let k = CString::new(k).unwrap();
        let mut out = -999;
        assert_eq!(
            unsafe { renhdrum_store_get(s, k.as_ptr(), &mut out) },
            RENHDRUM_OK
        );
        out
    }

    fn recommended(s: *const RenHdcStore) -> bool {
        let mut r = false;
        unsafe { renhdrum_store_is_recommended(s, &mut r) };
        r
    }

    #[test]
    fn keys_unique_and_ranges_sane() {
        let (mut n, mut stride) = (0, 0);
        let base = unsafe { renhdrum_options(&mut n, &mut stride) };
        assert_eq!(stride as usize, std::mem::size_of::<RenHdcOption>());
        let mut seen = std::collections::HashSet::new();
        for i in 0..n as usize {
            let o =
                unsafe { &*((base as *const u8).add(i * stride as usize) as *const RenHdcOption) };
            assert!(seen.insert(key(o)), "duplicate key {}", key(o));
            assert!(o.min <= o.def && o.def <= o.max, "{}", key(o));
            if o.requires >= 0 {
                assert!((o.requires as usize) < n as usize);
            }
        }
        assert_eq!(USB_INTERVALS_MS[OPTIONS[I_USB_INTERVAL].def as usize], 15);
        let opt_key = |i: usize| unsafe { CStr::from_ptr(OPTIONS[i].key) }.to_str().unwrap();
        assert_eq!(opt_key(19), "xbox_mode");
        assert_eq!(OPTIONS[19].max, 1);
        assert_eq!(opt_key(I_DS4_ENABLED), "ds4_enabled");
        assert_eq!(opt_key(I_DS4_ENABLED + 1), "ds4_strength");
        assert_eq!(opt_key(I_XBOX_TRIGGER_RUMBLE), "xbox_trigger_rumble");
        assert_eq!(opt_key(I_XBOX_REACTIVE_TRIGGERS), "xbox_reactive_triggers");
        assert_eq!(opt_key(I_DS_SPEAKER_TAPS), "dualsense_speaker_taps");
        assert_eq!(
            opt_key(I_DS_SPEAKER_TAPS_VOLUME),
            "dualsense_speaker_taps_volume"
        );
        assert_eq!(opt_key(I_GAIN), "gain");
        assert_eq!(opt_key(I_LOW_BOOST), "low_boost");
        assert_eq!(opt_key(I_XBOX_STRENGTH), "xbox_strength");
        assert_eq!(opt_key(I_XBOX_DETAIL), "xbox_detail");
        assert_eq!(opt_key(I_XBOX_ACCENTS), "xbox_accents");
        assert_eq!(opt_key(I_XBOX_TRIGGER_MIX), "xbox_trigger_mix");
    }

    #[test]
    fn hd_triggers_row_flags_and_requires_keys_match() {
        let opt_key = |i: usize| unsafe { CStr::from_ptr(OPTIONS[i].key) }.to_str().unwrap();
        assert_eq!(opt_key(I_DS_HD), "dualsense_hd_haptics");
        assert_eq!(
            unsafe { CStr::from_ptr(OPTIONS[I_DS_HD].label) }
                .to_str()
                .unwrap(),
            "HD Haptics+"
        );
        assert_eq!(opt_key(I_DS_TRIGGERS), "dualsense_hd_triggers");
        assert_eq!(OPTIONS[I_DS_TRIGGERS].def, 1);
        assert_eq!(
            opt_key(OPTIONS[I_DS_TRIGGERS].requires as usize),
            "dualsense_hd_haptics"
        );
        assert_eq!(opt_key(I_FLYDIGI_TRIGGERS), "flydigi_triggers");
        assert_eq!(opt_key(I_TRIGGER_STRENGTH), "trigger_strength");
        assert_eq!(opt_key(I_TRIGGER_SENSITIVITY), "trigger_sensitivity");
        for (i, o) in OPTIONS.iter().enumerate() {
            if i == I_DS_TRIGGERS
                || i == I_DS_TRIGGER_STRENGTH
                || i == I_DS_MATERIAL_SOUNDS
                || i == I_FLYDIGI_TRIGGERS
            {
                assert_ne!(o.flags & RENHDRUM_OPT_NEEDS_GAME_LAYER, 0);
                if i == I_DS_TRIGGER_STRENGTH || i == I_FLYDIGI_TRIGGERS {
                    assert_ne!(o.flags & RENHDRUM_OPT_LEGACY, 0);
                } else {
                    assert_eq!(o.flags & RENHDRUM_OPT_LEGACY, 0);
                }
            } else if i >= I_DS4_ENABLED {
                assert_eq!(o.flags, 0);
            } else if i >= I_DS_GAME_SOUNDS {
                assert_ne!(o.flags & RENHDRUM_OPT_NEEDS_GAME_AUDIO, 0);
            } else {
                assert_eq!(o.flags, 0, "unexpected flags on {}", opt_key(i));
            }
        }
        let expected_requires = [
            ("dualsense_hd_haptics", "dualsense_haptics"),
            ("dualsense_hd_triggers", "dualsense_hd_haptics"),
            ("dualsense_volume", "dualsense_haptics"),
            ("xbox_strength", "xbox_enabled"),
            ("xbox_detail", "xbox_mode"),
            ("xbox_accents", "xbox_mode"),
            ("xbox_trigger_mix", "xbox_mode"),
            ("dualsense_game_sounds", "dualsense_hd_haptics"),
            ("dualsense_game_sounds_volume", "dualsense_game_sounds"),
            ("dualsense_game_sounds_preset", "dualsense_game_sounds"),
            ("dualsense_snd_device", "dualsense_game_sounds"),
            ("dualsense_snd_weapon", "dualsense_game_sounds"),
            ("dualsense_snd_hit", "dualsense_game_sounds"),
            ("dualsense_snd_pickup", "dualsense_game_sounds"),
            ("dualsense_snd_ui", "dualsense_game_sounds"),
            ("dualsense_snd_alert", "dualsense_game_sounds"),
            ("dualsense_snd_env", "dualsense_game_sounds"),
            ("dualsense_snd_instrument", "dualsense_game_sounds"),
            ("dualsense_snd_race", "dualsense_game_sounds"),
            ("dualsense_snd_drift", "dualsense_game_sounds"),
            ("dualsense_trigger_strength", "dualsense_hd_triggers"),
            ("ds4_strength", "ds4_enabled"),
            ("xbox_trigger_rumble", "xbox_enabled"),
            ("xbox_reactive_triggers", "xbox_enabled"),
            ("dualsense_speaker_taps", "dualsense_hd_haptics"),
            ("dualsense_speaker_taps_volume", "dualsense_speaker_taps"),
            ("dualsense_material_sounds", "dualsense_hd_haptics"),
            ("trigger_sensitivity", "trigger_strength"),
        ];
        let mut actual_requires = Vec::new();
        for (i, o) in OPTIONS.iter().enumerate() {
            if o.requires >= 0 {
                actual_requires.push((opt_key(i), opt_key(o.requires as usize)));
            }
        }
        assert_eq!(actual_requires, expected_requires);
    }

    #[test]
    fn hd_triggers_store_roundtrip_and_config_unchanged() {
        let s = renhdrum_store_create();
        let mut cfg_before = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_before) },
            RENHDRUM_OK
        );
        assert_eq!(get(s, "dualsense_hd_triggers"), 1);
        assert!(recommended(s));

        assert_eq!(set(s, "dualsense_hd_triggers", 0), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_hd_triggers"), 0);
        assert!(!recommended(s));

        let mut cfg_after = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_after) },
            RENHDRUM_OK
        );
        assert_eq!(cfg_before, cfg_after);

        assert_eq!(set(s, "dualsense_hd_triggers", 5), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_hd_triggers"), 1);
        assert!(recommended(s));

        assert_eq!(set(s, "dualsense_hd_triggers", 0), RENHDRUM_OK);
        assert_eq!(unsafe { renhdrum_store_reset(s) }, RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_hd_triggers"), 1);
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn trigger_strength_row_default_100_and_roundtrip() {
        let s = renhdrum_store_create();
        assert_eq!(get(s, "dualsense_trigger_strength"), 3);
        assert!(recommended(s));
        assert_eq!(OPTIONS[I_DS_TRIGGER_STRENGTH].max, 3);
        assert_eq!(set(s, "dualsense_trigger_strength", 0), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_trigger_strength"), 0);
        assert!(!recommended(s));
        assert_eq!(set(s, "dualsense_trigger_strength", 9), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_trigger_strength"), 3);
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn default_store_is_recommended_standard() {
        let s = renhdrum_store_create();
        let mut cfg = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg) },
            RENHDRUM_OK
        );
        let mut expected = RumbleConfigController::default();
        HdRumblePreset::apply(HdRumblePresetKind::Standard, &mut expected);
        let mut expected = RenHdcConfig::from(&expected);
        expected.hd_rumble_experimental_bt_fast = true; // Detailed (5 ms) by default
        expected.xbox_trigger_rumble_off = true; // grips only by default
        assert_eq!(cfg, expected);
        assert_eq!(
            HdRumblePreset::detect(&RumbleConfigController::from(&cfg)),
            HdRumblePresetKind::Standard
        );
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn bluetooth_mode_compatible_is_custom_until_reset() {
        let s = renhdrum_store_create();
        assert_eq!(set(s, "switch_bt_mode", 1), RENHDRUM_OK);
        let mut cfg = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        unsafe { renhdrum_store_to_config(s, &mut cfg) };
        assert_eq!(cfg.hd_rumble_bluetooth_level, 4);
        assert!(!cfg.hd_rumble_experimental_bt_fast);
        assert!(!recommended(s));
        unsafe { renhdrum_store_reset(s) };
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn unknown_key_errors_and_values_clamp() {
        let s = renhdrum_store_create();
        assert_eq!(set(s, "nope", 1), RENHDRUM_ERR_INVALID_ARG);
        let k = CString::new("nope").unwrap();
        let mut out = 0;
        assert_eq!(
            unsafe { renhdrum_store_get(s, k.as_ptr(), &mut out) },
            RENHDRUM_ERR_INVALID_ARG
        );
        set(s, "gain", 5000);
        assert_eq!(get(s, "gain"), 1000);
        set(s, "gain", -3);
        assert_eq!(get(s, "gain"), 25);
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn mapped_keys_reach_config() {
        let s = renhdrum_store_create();
        assert_eq!(get(s, "xbox_trigger_rumble"), 0);
        let mut default_cfg = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        unsafe { renhdrum_store_to_config(s, &mut default_cfg) };
        assert!(default_cfg.xbox_trigger_rumble_off);

        set(s, "dualsense_hd_haptics", 0);
        set(s, "usb_interval_ms", 3);
        set(s, "dualsense_volume", 40);
        set(s, "xbox_trigger_rumble", 1);
        let mut cfg = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        unsafe { renhdrum_store_to_config(s, &mut cfg) };
        assert!(cfg.dualsense_hd_haptics_off);
        assert!(!cfg.xbox_trigger_rumble_off);
        assert_eq!(cfg.hd_rumble_usb_interval_ms, 30);
        assert_eq!(cfg.dualsense_haptics_volume, 40);
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn table_covers_ui_guidelines_keys() {
        let md = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/docs/integration/ui-guidelines.md"
        ))
        .unwrap();
        let mut checked = 0;
        for line in md.lines().filter(|l| l.starts_with("| `")) {
            let first = line.split('|').nth(1).unwrap();
            for (i, part) in first.split('`').enumerate() {
                if i % 2 == 1 {
                    assert!(
                        find(CString::new(part).unwrap().as_ptr()).is_some(),
                        "missing key {part}"
                    );
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, OPTIONS.len());
    }

    #[test]
    fn shape_amplitude_rejects_bad_input_and_is_monotone() {
        for boost in [0, 25, 50, 100] {
            let s = renhdrum_store_create();
            set(s, "low_boost", boost);
            let f = |a: f32| unsafe { renhdrum_store_shape_amplitude(s, a) };
            for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.5] {
                assert_eq!(f(bad), 0.0, "boost {boost} input {bad}");
            }
            assert_eq!(f(0.0), 0.0);
            assert!(f(1.0) <= 1.0);
            let eps = 1e-6;
            assert!(
                (f(0.02 - eps) - f(0.02 + eps)).abs() < 1e-4,
                "boost {boost}"
            );
            let mut prev = 0.0f32;
            for i in 0..=1000 {
                let v = f(i as f32 / 1000.0);
                assert!(v.is_finite() && v >= prev, "boost {boost} i {i}");
                prev = v;
            }
            if boost == 100 {
                assert!(f(0.40) / f(0.05) > 1.0);
            }
            unsafe { renhdrum_store_destroy(s) };
        }
    }

    #[test]
    fn shape_amplitude_matches_cpp_formula() {
        let cases = [
            (100, 0, 0.3f64),
            (400, 0, 0.1),
            (100, 50, 0.01),
            (100, 50, 0.5),
            (1000, 100, 0.9),
        ];
        for (gain, boost, a) in cases {
            let s = renhdrum_store_create();
            set(s, "gain", gain);
            set(s, "low_boost", boost);
            let got = unsafe { renhdrum_store_shape_amplitude(s, a as f32) } as f64;
            let x = (a * gain as f64 / 100.0).min(1.0);
            let want = if boost == 0 {
                x
            } else {
                let e = 1.0 - 0.006 * boost as f64;
                if x < 0.02 {
                    0.02f64.powf(e) * (x / 0.02).powi(2)
                } else {
                    x.powf(e)
                }
            };
            assert!(
                (got - want).abs() < 1e-6,
                "({gain},{boost},{a}): {got} vs {want}"
            );
            unsafe { renhdrum_store_destroy(s) };
        }
        let s = renhdrum_store_create();
        assert_eq!(unsafe { renhdrum_store_shape_amplitude(s, 0.37) }, 0.37);
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn old_erm_xbox_mode_value_clamps_to_direct() {
        let s = renhdrum_store_create();
        let key = std::ffi::CString::new("xbox_mode").unwrap();
        let mut out = -1;
        unsafe {
            assert_eq!(renhdrum_store_set(s, key.as_ptr(), 2), RENHDRUM_OK);
            assert_eq!(renhdrum_store_get(s, key.as_ptr(), &mut out), RENHDRUM_OK);
            assert!(out <= 1);
            renhdrum_store_destroy(s);
        }
    }

    #[test]
    fn to_config_clamps_out_of_range_usb_interval() {
        let s = renhdrum_store_create();
        unsafe {
            (*s).values[I_USB_INTERVAL] = -5;
            assert_eq!((*s).to_config().hd_rumble_usb_interval_ms, 10);
            (*s).values[I_USB_INTERVAL] = 99;
            assert_eq!((*s).to_config().hd_rumble_usb_interval_ms, 30);
            renhdrum_store_destroy(s);
        }
    }

    #[test]
    fn game_sounds_presets_defaults_recommended_and_config_unchanged() {
        let s = renhdrum_store_create();
        let mut cfg_before = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_before) },
            RENHDRUM_OK
        );
        assert!(recommended(s));

        let snd_keys = [
            "dualsense_snd_device",
            "dualsense_snd_weapon",
            "dualsense_snd_hit",
            "dualsense_snd_pickup",
            "dualsense_snd_ui",
            "dualsense_snd_alert",
            "dualsense_snd_env",
            "dualsense_snd_instrument",
            "dualsense_snd_race",
            "dualsense_snd_drift",
        ];
        let read_all =
            |st: *const RenHdcStore| -> Vec<i32> { snd_keys.iter().map(|k| get(st, k)).collect() };

        // Standard default (N1 Table B): DEVICE=1, ALERT=1, ENV=0, rest 2.
        assert_eq!(get(s, "dualsense_game_sounds"), 1);
        assert_eq!(get(s, "dualsense_game_sounds_volume"), 100);
        assert_eq!(get(s, "dualsense_game_sounds_preset"), 1);
        assert_eq!(read_all(s), vec![1, 2, 2, 2, 2, 1, 0, 2, 2, 2]);

        // Switch to Minimal (0): only DEVICE + ALERT = 1, rest 0.
        assert_eq!(set(s, "dualsense_game_sounds_preset", 0), RENHDRUM_OK);
        assert_eq!(read_all(s), vec![1, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
        assert!(!recommended(s));

        // Switch to Extended (2): ENV becomes Both (2).
        assert_eq!(set(s, "dualsense_game_sounds_preset", 2), RENHDRUM_OK);
        assert_eq!(read_all(s), vec![1, 2, 2, 2, 2, 1, 2, 2, 2, 2]);
        assert!(!recommended(s));

        // Switch back to Standard (1): restores recommended defaults.
        assert_eq!(set(s, "dualsense_game_sounds_preset", 1), RENHDRUM_OK);
        assert_eq!(read_all(s), vec![1, 2, 2, 2, 2, 1, 0, 2, 2, 2]);
        assert!(recommended(s));

        // Toggling master / volume / individual row affects recommended, never RenHdcConfig.
        assert_eq!(set(s, "dualsense_game_sounds_volume", 150), RENHDRUM_OK);
        assert!(!recommended(s));
        assert_eq!(set(s, "dualsense_game_sounds", 0), RENHDRUM_OK);
        let mut cfg_after = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_after) },
            RENHDRUM_OK
        );
        assert_eq!(cfg_before, cfg_after);

        assert_eq!(unsafe { renhdrum_store_reset(s) }, RENHDRUM_OK);
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn xbox_reactive_triggers_row_roundtrip_and_config_unchanged() {
        let s = renhdrum_store_create();
        let mut cfg_before = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_before) },
            RENHDRUM_OK
        );
        assert_eq!(get(s, "xbox_reactive_triggers"), 1);
        assert!(recommended(s));

        assert_eq!(set(s, "xbox_reactive_triggers", 0), RENHDRUM_OK);
        assert_eq!(get(s, "xbox_reactive_triggers"), 0);
        assert!(!recommended(s));

        let mut cfg_after = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_after) },
            RENHDRUM_OK
        );
        assert_eq!(cfg_before, cfg_after);

        assert_eq!(set(s, "xbox_reactive_triggers", 9), RENHDRUM_OK);
        assert_eq!(get(s, "xbox_reactive_triggers"), 1);
        assert!(recommended(s));

        assert_eq!(set(s, "xbox_reactive_triggers", 0), RENHDRUM_OK);
        assert_eq!(unsafe { renhdrum_store_reset(s) }, RENHDRUM_OK);
        assert_eq!(get(s, "xbox_reactive_triggers"), 1);
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn speaker_taps_row_roundtrip_and_config_unchanged() {
        let s = renhdrum_store_create();
        let mut cfg_before = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_before) },
            RENHDRUM_OK
        );
        assert_eq!(get(s, "dualsense_speaker_taps"), 1);
        assert!(recommended(s));

        assert_eq!(set(s, "dualsense_speaker_taps", 0), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_speaker_taps"), 0);
        assert!(!recommended(s));

        let mut cfg_after = unsafe { std::mem::zeroed::<RenHdcConfig>() };
        assert_eq!(
            unsafe { renhdrum_store_to_config(s, &mut cfg_after) },
            RENHDRUM_OK
        );
        assert_eq!(cfg_before, cfg_after);

        assert_eq!(set(s, "dualsense_speaker_taps", 9), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_speaker_taps"), 1);
        assert!(recommended(s));

        assert_eq!(set(s, "dualsense_speaker_taps", 0), RENHDRUM_OK);
        assert_eq!(unsafe { renhdrum_store_reset(s) }, RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_speaker_taps"), 1);
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn speaker_taps_volume_row_roundtrip() {
        let s = renhdrum_store_create();
        assert_eq!(get(s, "dualsense_speaker_taps_volume"), 60);
        assert_eq!(set(s, "dualsense_speaker_taps_volume", 30), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_speaker_taps_volume"), 30);
        assert!(!recommended(s));
        assert_eq!(set(s, "dualsense_speaker_taps_volume", 150), RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_speaker_taps_volume"), 100);
        assert_eq!(unsafe { renhdrum_store_reset(s) }, RENHDRUM_OK);
        assert_eq!(get(s, "dualsense_speaker_taps_volume"), 60);
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }

    #[test]
    fn flydigi_triggers_row_and_common_masks() {
        for idx in [I_ENABLE, I_GAIN, I_LOW_BOOST] {
            assert_eq!(OPTIONS[idx].devices & (DS4 | FLY), DS4 | FLY);
        }
        let row = &OPTIONS[I_FLYDIGI_TRIGGERS];
        assert_eq!(
            unsafe { CStr::from_ptr(row.key) }.to_str().unwrap(),
            "flydigi_triggers"
        );
        assert_eq!(row.kind, CHOICE);
        assert_eq!((row.min, row.max, row.step, row.def), (0, 4, 1, 4));
        assert_eq!(row.devices, FLY);
        assert_eq!(
            row.flags,
            RENHDRUM_OPT_NEEDS_GAME_LAYER | RENHDRUM_OPT_LEGACY
        );
        assert_eq!(
            unsafe { CStr::from_ptr(row.choices) }.to_str().unwrap(),
            "Off|Rumble only|Light|Medium|Strong"
        );
        let s = renhdrum_store_create();
        assert_eq!(get(s, "flydigi_triggers"), 4);
        assert!(recommended(s));
        assert_eq!(set(s, "flydigi_triggers", 1), RENHDRUM_OK);
        assert_eq!(get(s, "flydigi_triggers"), 1);
        assert!(!recommended(s));
        assert_eq!(set(s, "flydigi_triggers", 9), RENHDRUM_OK);
        assert_eq!(get(s, "flydigi_triggers"), 4);
        assert!(recommended(s));
        unsafe { renhdrum_store_destroy(s) };
    }
}
