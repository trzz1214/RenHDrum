//! Joy-Con 2 (057E:2066 right, 057E:2067 left): 33-byte Bluetooth rumble packet of one half.

use super::pro2::{encode_block, Pro2Rumble};

pub const JOYCON2_REPORT_SIZE: usize = 33;

/// Same encoding and 15 ms pacing as the Switch 2 Pro Controller, for one Joy-Con 2.
#[derive(Debug, Clone)]
pub struct JoyCon2Rumble {
    core: Pro2Rumble,
    is_right: bool,
    solo: bool,
    seq: u8,
}

impl JoyCon2Rumble {
    pub fn new(is_right: bool, amp_ceiling: u16) -> Self {
        Self {
            core: Pro2Rumble::new(amp_ceiling),
            is_right,
            solo: false,
            seq: 0,
        }
    }

    /// `solo`: this Joy-Con is the player's only one and plays the stronger side of each band.
    pub fn set_solo(&mut self, solo: bool) {
        if self.solo && !solo {
            self.core.clear_side(!self.is_right);
        }
        self.solo = solo;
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
        if self.solo || is_right == self.is_right {
            self.core.push_half_sample(now_us, is_right, al, fl, ah, fh);
        }
    }

    pub fn build_report(&mut self, now_us: i64, out: &mut [u8; JOYCON2_REPORT_SIZE]) -> bool {
        let Some(sides) = self.core.next_samples(now_us) else {
            return false;
        };
        let mut own = sides[usize::from(self.is_right)];
        if self.solo {
            let ceiling = self.core.amp_ceiling();
            for (s, other) in own.iter_mut().zip(sides[usize::from(!self.is_right)]) {
                s.merge_peak(other);
                s.limit(ceiling);
            }
        }
        self.write(&encode_block(self.seq, &own), out);
        true
    }

    pub fn silent_report(&mut self, out: &mut [u8; JOYCON2_REPORT_SIZE]) {
        self.write(&encode_block(self.seq, &Default::default()), out);
    }

    fn write(&mut self, block: &[u8; 16], out: &mut [u8; JOYCON2_REPORT_SIZE]) {
        out[0] = 0;
        out[1..17].copy_from_slice(block);
        out[17..33].copy_from_slice(block);
        self.seq = (self.seq + 1) & 0x0F;
    }
}
