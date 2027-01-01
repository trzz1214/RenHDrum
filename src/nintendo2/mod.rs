//! HD Rumble 2 packets for the Switch 2 Pro Controller and Joy-Con 2 (experimental).
//!
//! The host opens the connection to the controller and sends the packets built here.

pub mod joycon2;
pub mod pro2;

pub use pro2::{
    amp_codes, encode_sample, freq_code, Pro2Rumble, PRO2_AMP_CEILING_DEFAULT, PRO2_FREQ_CODE_MAX,
    PRO2_REPORT_SIZE, PRO2_SLOT_US,
};
