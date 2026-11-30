use std::ffi::{CStr, CString};
use std::os::raw::c_char;

use renhdrum::{
    renhdrum_sound_table_add_bars, renhdrum_sound_table_classify_wave, renhdrum_sound_table_create,
    renhdrum_sound_table_destroy, renhdrum_sound_table_name_of, renhdrum_sound_table_set_rules,
    RENHDRUM_ERR_DECODE_FAILED, RENHDRUM_ERR_INVALID_ARG, RENHDRUM_ERR_NULL_PTR,
    RENHDRUM_SND_DEVICE, RENHDRUM_SND_NONE, RENHDRUM_SND_PICKUP, RENHDRUM_SND_WEAPON,
};

fn make_amta_v5(name: &str) -> Vec<u8> {
    let mut buf = Vec::new();
    buf.extend_from_slice(b"AMTA");
    buf.extend_from_slice(&[0xFF, 0xFE]);
    buf.extend_from_slice(&0x0500u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.resize(0x24, 0);
    buf.extend_from_slice(&0x24u32.to_le_bytes());
    buf.resize(0x48, 0);
    buf.extend_from_slice(name.as_bytes());
    buf.push(0);
    while !buf.len().is_multiple_of(4) {
        buf.push(0);
    }
    let sz = (buf.len() as u32).to_le_bytes();
    buf[0x08..0x0C].copy_from_slice(&sz);
    buf
}

fn make_bwav_head(crc: u32) -> Vec<u8> {
    let mut b = vec![0u8; 0x80];
    b[0..4].copy_from_slice(b"BWAV");
    b[4..6].copy_from_slice(&[0xFF, 0xFE]);
    b[6..8].copy_from_slice(&1u16.to_le_bytes());
    b[8..12].copy_from_slice(&crc.to_le_bytes());
    b[12..14].copy_from_slice(&1u16.to_le_bytes());
    b[14..16].copy_from_slice(&1u16.to_le_bytes());
    b
}

fn make_bars(entries: &[(&str, u32)]) -> Vec<u8> {
    let count = entries.len();
    let crc_off = 0x10usize;
    let off_table = crc_off + count * 4;
    let payload_off = off_table + count * 8;
    let mut buf = vec![0u8; payload_off];
    buf[0..4].copy_from_slice(b"BARS");
    buf[0x08..0x0A].copy_from_slice(&[0xFF, 0xFE]);
    buf[0x0A..0x0C].copy_from_slice(&0x0101u16.to_le_bytes());
    buf[0x0C..0x10].copy_from_slice(&(count as u32).to_le_bytes());

    for (i, &(name, crc)) in entries.iter().enumerate() {
        let h = ((i as u32) + 1) * 100;
        buf[crc_off + i * 4..crc_off + i * 4 + 4].copy_from_slice(&h.to_le_bytes());
        let amta_off = buf.len() as u32;
        buf.extend_from_slice(&make_amta_v5(name));
        while !buf.len().is_multiple_of(64) {
            buf.push(0);
        }
        let wave_off = buf.len() as u32;
        buf.extend_from_slice(&make_bwav_head(crc));
        let p = off_table + i * 8;
        buf[p..p + 4].copy_from_slice(&amta_off.to_le_bytes());
        buf[p + 4..p + 8].copy_from_slice(&wave_off.to_le_bytes());
    }
    let total = (buf.len() as u32).to_le_bytes();
    buf[0x04..0x08].copy_from_slice(&total);
    buf
}

#[test]
fn sound_table_ffi_roundtrip_and_error_paths() {
    unsafe {
        renhdrum_sound_table_destroy(std::ptr::null_mut());
        assert_eq!(
            renhdrum_sound_table_add_bars(std::ptr::null_mut(), [0u8; 4].as_ptr(), 4),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_sound_table_set_rules(std::ptr::null_mut(), c"Weapon_=WEAPON".as_ptr()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_sound_table_classify_wave(std::ptr::null(), [0u8; 16].as_ptr(), 16),
            RENHDRUM_SND_NONE
        );

        let tbl = renhdrum_sound_table_create();
        assert!(!tbl.is_null());

        let mut buf = [0 as c_char; 64];
        assert_eq!(
            renhdrum_sound_table_add_bars(tbl, std::ptr::null(), 16),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_sound_table_add_bars(tbl, [0u8; 4].as_ptr(), 4),
            RENHDRUM_ERR_DECODE_FAILED
        );
        assert_eq!(
            renhdrum_sound_table_set_rules(tbl, std::ptr::null()),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_sound_table_name_of(tbl, 0x1234, std::ptr::null_mut(), 16),
            RENHDRUM_ERR_NULL_PTR
        );
        assert_eq!(
            renhdrum_sound_table_name_of(tbl, 0x1234, buf.as_mut_ptr(), 0),
            RENHDRUM_ERR_INVALID_ARG
        );

        let bars = make_bars(&[
            ("Weapon_Range_Bow", 0xCAFE_0001),
            ("Weapon_Range_Bow_Mute", 0xCAFE_0002),
            ("Device_Radio_Beep", 0xCAFE_0003),
            ("Item_Rupee_Green", 0xCAFE_0004),
        ]);
        assert_eq!(
            renhdrum_sound_table_add_bars(tbl, bars.as_ptr(), bars.len()),
            4
        );

        let rules = CString::new(
            "# rules\nWeapon_Range_=WEAPON\nWeapon_Range_Bow_Mute=NONE\nDevice_=DEVICE\nItem_=PICKUP\n",
        )
        .unwrap();
        assert_eq!(renhdrum_sound_table_set_rules(tbl, rules.as_ptr()), 4);

        let w1 = make_bwav_head(0xCAFE_0001);
        let w2 = make_bwav_head(0xCAFE_0002);
        let w3 = make_bwav_head(0xCAFE_0003);
        let w4 = make_bwav_head(0xCAFE_0004);
        let w_unknown = make_bwav_head(0x9999_9999);

        assert_eq!(
            renhdrum_sound_table_classify_wave(tbl, w1.as_ptr(), 16),
            RENHDRUM_SND_WEAPON
        );
        assert_eq!(
            renhdrum_sound_table_classify_wave(tbl, w2.as_ptr(), 16),
            RENHDRUM_SND_NONE
        );
        assert_eq!(
            renhdrum_sound_table_classify_wave(tbl, w3.as_ptr(), w3.len()),
            RENHDRUM_SND_DEVICE
        );
        assert_eq!(
            renhdrum_sound_table_classify_wave(tbl, w4.as_ptr(), 16),
            RENHDRUM_SND_PICKUP
        );
        assert_eq!(
            renhdrum_sound_table_classify_wave(tbl, w_unknown.as_ptr(), 16),
            RENHDRUM_SND_NONE
        );
        assert_eq!(
            renhdrum_sound_table_classify_wave(tbl, w1.as_ptr(), 15),
            RENHDRUM_SND_NONE
        );

        // name_of: exact fit, too small, unknown CRC
        let len = renhdrum_sound_table_name_of(tbl, 0xCAFE_0001, buf.as_mut_ptr(), buf.len());
        assert_eq!(len, "Weapon_Range_Bow".len() as i32);
        assert_eq!(
            CStr::from_ptr(buf.as_ptr()).to_str().unwrap(),
            "Weapon_Range_Bow"
        );
        assert_eq!(
            renhdrum_sound_table_name_of(tbl, 0xCAFE_0001, buf.as_mut_ptr(), 5),
            RENHDRUM_ERR_INVALID_ARG
        );
        assert_eq!(
            renhdrum_sound_table_name_of(tbl, 0x9999_9999, buf.as_mut_ptr(), buf.len()),
            0
        );
        assert_eq!(buf[0], 0);

        renhdrum_sound_table_destroy(tbl);
    }
}
