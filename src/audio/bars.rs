//! Nintendo AAL BARS / AMTA / BWAV sound-name lookup and rule-based class assignment.
//!
//! Host applications decompress `.bars.zs` archives (if Zstd-compressed) and feed the raw BARS
//! bytes via [`SoundTable::add_bars`]. At runtime, passing the first `>= 16` bytes of a BWAV
//! header lets RenHDrum read its sample-data CRC32 at `+0x08`, resolve the asset name, and
//! apply longest-prefix rules (`prefix=CLASS`) to produce a [`SoundClass`].

use std::collections::HashMap;

use crate::dualsense::SoundClass;

const BARS_HEADER_SIZE: usize = 16;
const BWAV_HEADER_MIN_SIZE: usize = 16;
const AMTA_MIN_SIZE: usize = 24;
const AMTA_V3_HEADER_SIZE: usize = 28;
const AMTA_V5_REL_OFFSET_POS: usize = 0x24;
const AMTA_V5_MIN_SIZE: usize = 0x28;
const CHUNK_HEADER_SIZE: usize = 8;

/// Errors returned when parsing BARS, AMTA, or BWAV headers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarsError {
    Truncated,
    InvalidMagic,
    InvalidBom,
    UnsupportedVersion,
    OutOfBounds,
    InvalidAmta,
    InvalidBwav,
    InvalidUtf8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Endian {
    Little,
    Big,
}

#[inline]
fn parse_bom(bytes: &[u8], off: usize) -> Result<Endian, BarsError> {
    let hi = *bytes.get(off).ok_or(BarsError::Truncated)?;
    let lo = *bytes.get(off + 1).ok_or(BarsError::Truncated)?;
    match [hi, lo] {
        // 0xFEFF in LE = [0xFF, 0xFE]; 0xFEFF in BE = [0xFE, 0xFF].
        [0xFF, 0xFE] => Ok(Endian::Little),
        [0xFE, 0xFF] => Ok(Endian::Big),
        _ => Err(BarsError::InvalidBom),
    }
}

#[inline]
fn read_u16(bytes: &[u8], off: usize, endian: Endian) -> Result<u16, BarsError> {
    let end = off.checked_add(2).ok_or(BarsError::OutOfBounds)?;
    let slice = bytes.get(off..end).ok_or(BarsError::Truncated)?;
    let arr = [slice[0], slice[1]];
    Ok(match endian {
        Endian::Little => u16::from_le_bytes(arr),
        Endian::Big => u16::from_be_bytes(arr),
    })
}

#[inline]
fn read_u32(bytes: &[u8], off: usize, endian: Endian) -> Result<u32, BarsError> {
    let end = off.checked_add(4).ok_or(BarsError::OutOfBounds)?;
    let slice = bytes.get(off..end).ok_or(BarsError::Truncated)?;
    let arr = [slice[0], slice[1], slice[2], slice[3]];
    Ok(match endian {
        Endian::Little => u32::from_le_bytes(arr),
        Endian::Big => u32::from_be_bytes(arr),
    })
}

#[inline]
fn read_c_str(bytes: &[u8], start: usize, end: usize) -> Result<String, BarsError> {
    if start >= end || end > bytes.len() {
        return Err(BarsError::OutOfBounds);
    }
    let slice = &bytes[start..end];
    let nul_pos = slice
        .iter()
        .position(|&b| b == 0)
        .ok_or(BarsError::InvalidAmta)?;
    let s = std::str::from_utf8(&slice[..nul_pos]).map_err(|_| BarsError::InvalidUtf8)?;
    Ok(s.to_owned())
}

/// Reads the sample-data CRC32 at offset `+0x08` from the start of a BWAV header.
pub fn parse_bwav_crc32(wave_head: &[u8]) -> Result<u32, BarsError> {
    if wave_head.len() < BWAV_HEADER_MIN_SIZE {
        return Err(BarsError::Truncated);
    }
    if &wave_head[0..4] != b"BWAV" {
        return Err(BarsError::InvalidBwav);
    }
    let endian = parse_bom(wave_head, 4)?;
    read_u32(wave_head, 8, endian)
}

/// Parses an AMTA metadata block within `bytes[..limit]` and returns its asset name.
fn parse_amta_name(bytes: &[u8], amta_off: usize, limit: usize) -> Result<String, BarsError> {
    let min_end = amta_off
        .checked_add(AMTA_MIN_SIZE)
        .ok_or(BarsError::OutOfBounds)?;
    if min_end > limit {
        return Err(BarsError::Truncated);
    }
    if &bytes[amta_off..amta_off + 4] != b"AMTA" {
        return Err(BarsError::InvalidAmta);
    }
    let endian = parse_bom(bytes, amta_off + 4)?;
    let version = read_u16(bytes, amta_off + 6, endian)?;
    let amta_size = read_u32(bytes, amta_off + 8, endian)? as usize;
    if amta_size < AMTA_MIN_SIZE {
        return Err(BarsError::InvalidAmta);
    }
    let amta_end = amta_off
        .checked_add(amta_size)
        .ok_or(BarsError::OutOfBounds)?;
    if amta_end > limit {
        return Err(BarsError::OutOfBounds);
    }

    // Standard AMTA stores 0x0100/0x0300/0x0400/0x0500, though some tools write major in the low byte.
    let major = if (version >> 8) != 0 {
        version >> 8
    } else {
        version & 0xFF
    };

    match major {
        5 => {
            if amta_size < AMTA_V5_MIN_SIZE {
                return Err(BarsError::InvalidAmta);
            }
            let rel_off = read_u32(bytes, amta_off + AMTA_V5_REL_OFFSET_POS, endian)? as usize;
            if rel_off == 0 {
                return Err(BarsError::InvalidAmta);
            }
            let name_start = amta_off
                .checked_add(AMTA_V5_REL_OFFSET_POS)
                .and_then(|p| p.checked_add(rel_off))
                .ok_or(BarsError::OutOfBounds)?;
            if name_start >= amta_end {
                return Err(BarsError::OutOfBounds);
            }
            read_c_str(bytes, name_start, amta_end)
        }
        1 | 3 | 4 => {
            let data_rel = read_u32(bytes, amta_off + 0x0C, endian)? as usize;
            let strg_rel = if major >= 3 {
                if amta_size < AMTA_V3_HEADER_SIZE {
                    return Err(BarsError::InvalidAmta);
                }
                read_u32(bytes, amta_off + 0x18, endian)? as usize
            } else {
                read_u32(bytes, amta_off + 0x14, endian)? as usize
            };

            let data_off = amta_off
                .checked_add(data_rel)
                .ok_or(BarsError::OutOfBounds)?;
            let data_hdr_end = data_off
                .checked_add(CHUNK_HEADER_SIZE + 4)
                .ok_or(BarsError::OutOfBounds)?;
            if data_hdr_end > amta_end {
                return Err(BarsError::OutOfBounds);
            }
            if &bytes[data_off..data_off + 4] != b"DATA" {
                return Err(BarsError::InvalidAmta);
            }
            let data_body_size = read_u32(bytes, data_off + 4, endian)? as usize;
            if data_body_size < 4 {
                return Err(BarsError::InvalidAmta);
            }
            let data_end = data_off
                .checked_add(CHUNK_HEADER_SIZE)
                .and_then(|p| p.checked_add(data_body_size))
                .ok_or(BarsError::OutOfBounds)?;
            if data_end > amta_end {
                return Err(BarsError::OutOfBounds);
            }
            let name_off = read_u32(bytes, data_off + CHUNK_HEADER_SIZE, endian)? as usize;

            let strg_off = amta_off
                .checked_add(strg_rel)
                .ok_or(BarsError::OutOfBounds)?;
            let strg_body_start = strg_off
                .checked_add(CHUNK_HEADER_SIZE)
                .ok_or(BarsError::OutOfBounds)?;
            if strg_body_start > amta_end {
                return Err(BarsError::OutOfBounds);
            }
            if &bytes[strg_off..strg_off + 4] != b"STRG" {
                return Err(BarsError::InvalidAmta);
            }
            let strg_body_size = read_u32(bytes, strg_off + 4, endian)? as usize;
            let strg_body_end = strg_body_start
                .checked_add(strg_body_size)
                .ok_or(BarsError::OutOfBounds)?;
            if strg_body_end > amta_end {
                return Err(BarsError::OutOfBounds);
            }
            let name_start = strg_body_start
                .checked_add(name_off)
                .ok_or(BarsError::OutOfBounds)?;
            if name_start >= strg_body_end {
                return Err(BarsError::OutOfBounds);
            }
            read_c_str(bytes, name_start, strg_body_end)
        }
        _ => Err(BarsError::UnsupportedVersion),
    }
}

/// Parses a decompressed BARS archive and returns `(bwav_crc32, asset_name)` pairs in table order.
pub fn parse_bars(bytes: &[u8]) -> Result<Vec<(u32, String)>, BarsError> {
    if bytes.len() < BARS_HEADER_SIZE {
        return Err(BarsError::Truncated);
    }
    if &bytes[0..4] != b"BARS" {
        return Err(BarsError::InvalidMagic);
    }
    let endian = parse_bom(bytes, 0x08)?;
    let file_size = read_u32(bytes, 0x04, endian)? as usize;
    if file_size < BARS_HEADER_SIZE || file_size > bytes.len() {
        return Err(if file_size > bytes.len() {
            BarsError::Truncated
        } else {
            BarsError::OutOfBounds
        });
    }
    let limit = file_size;
    let version = read_u16(bytes, 0x0A, endian)?;
    let major = version >> 8;
    if major != 1 {
        return Err(BarsError::UnsupportedVersion);
    }

    let count = read_u32(bytes, 0x0C, endian)? as usize;
    let crc_bytes = count.checked_mul(4).ok_or(BarsError::OutOfBounds)?;
    let crc_end = BARS_HEADER_SIZE
        .checked_add(crc_bytes)
        .ok_or(BarsError::OutOfBounds)?;
    let offset_bytes = count.checked_mul(8).ok_or(BarsError::OutOfBounds)?;
    let offsets_end = crc_end
        .checked_add(offset_bytes)
        .ok_or(BarsError::OutOfBounds)?;
    if offsets_end > limit {
        return Err(BarsError::Truncated);
    }

    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let entry_off = crc_end + i * 8;
        let amta_off = read_u32(bytes, entry_off, endian)?;
        let wave_off = read_u32(bytes, entry_off + 4, endian)?;
        if amta_off == u32::MAX || wave_off == u32::MAX {
            continue;
        }
        let amta_idx = amta_off as usize;
        let wave_idx = wave_off as usize;
        if amta_idx >= limit || wave_idx >= limit {
            return Err(BarsError::OutOfBounds);
        }
        let wave_min_end = wave_idx
            .checked_add(BWAV_HEADER_MIN_SIZE)
            .ok_or(BarsError::OutOfBounds)?;
        if wave_min_end > limit {
            return Err(BarsError::Truncated);
        }

        let wave_slice = &bytes[wave_idx..limit];
        // Older Switch titles pack FWAV / FSTP inside BARS; they carry no BWAV +0x08 CRC32.
        if &wave_slice[0..4] == b"FWAV" || &wave_slice[0..4] == b"FSTP" {
            continue;
        }

        let crc = parse_bwav_crc32(wave_slice)?;
        let name = parse_amta_name(bytes, amta_idx, limit)?;
        entries.push((crc, name));
    }
    Ok(entries)
}

fn parse_sound_class(raw: &str) -> Option<SoundClass> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "NONE" | "OFF" => Some(SoundClass::None),
        "DEVICE" => Some(SoundClass::Device),
        "WEAPON" => Some(SoundClass::Weapon),
        "HIT" => Some(SoundClass::Hit),
        "PICKUP" => Some(SoundClass::Pickup),
        "UI" => Some(SoundClass::Ui),
        "ALERT" => Some(SoundClass::Alert),
        "ENV" => Some(SoundClass::Env),
        "INSTRUMENT" => Some(SoundClass::Instrument),
        "RACE" => Some(SoundClass::Race),
        "DRIFT" => Some(SoundClass::Drift),
        _ => None,
    }
}

/// Maps BWAV sample CRC32 values (from BARS archives) to asset names and speaker sound classes.
#[derive(Debug, Default, Clone)]
pub struct SoundTable {
    /// CRC32 -> asset name. When multiple AMTA entries share one BWAV (e.g. ACNH), the first
    /// name encountered in table order wins and subsequent duplicates for that CRC32 are ignored.
    names: HashMap<u32, String>,
    /// `(prefix, class)` rules sorted longest-prefix first.
    rules: Vec<(String, SoundClass)>,
}

impl SoundTable {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a decompressed BARS archive and merges its entries into the table.
    /// Returns the number of newly added CRC32 entries. If parsing fails, the table is unchanged.
    /// When multiple AMTA entries point to the same BWAV CRC32, the first name in table order is kept.
    pub fn add_bars(&mut self, bytes: &[u8]) -> Result<usize, BarsError> {
        let parsed = parse_bars(bytes)?;
        let mut added = 0usize;
        for (crc, name) in parsed {
            self.names.entry(crc).or_insert_with(|| {
                added += 1;
                name
            });
        }
        Ok(added)
    }

    /// Replaces the prefix-to-class rules (`prefix=CLASS`, `#` comments).
    /// Longest matching prefix wins; returns the number of active rules.
    pub fn set_rules(&mut self, rules_text: &str) -> usize {
        let mut map: HashMap<String, SoundClass> = HashMap::new();
        for raw_line in rules_text.lines() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let Some((prefix_raw, cls_raw)) = line.split_once('=') else {
                continue;
            };
            let prefix = prefix_raw.trim();
            if prefix.is_empty() {
                continue;
            }
            if let Some(cls) = parse_sound_class(cls_raw) {
                map.insert(prefix.to_owned(), cls);
            }
        }
        let mut rules: Vec<(String, SoundClass)> = map.into_iter().collect();
        rules.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        self.rules = rules;
        self.rules.len()
    }

    /// Classifies an asset name using the longest matching prefix rule, or `SoundClass::None`.
    pub fn classify_name(&self, name: &str) -> SoundClass {
        for (prefix, cls) in &self.rules {
            if name.starts_with(prefix.as_str()) {
                return *cls;
            }
        }
        SoundClass::None
    }

    /// Reads the CRC32 from a BWAV header (`>= 16` bytes), resolves its name, and returns its class.
    /// Returns `SoundClass::None` for invalid headers, unknown CRCs, or unmatched names.
    pub fn classify_wave(&self, wave_head: &[u8]) -> SoundClass {
        let Ok(crc) = parse_bwav_crc32(wave_head) else {
            return SoundClass::None;
        };
        let Some(name) = self.names.get(&crc) else {
            return SoundClass::None;
        };
        self.classify_name(name)
    }

    /// Looks up the first registered asset name for `crc`.
    pub fn name_of(&self, crc: u32) -> Option<&str> {
        self.names.get(&crc).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy)]
    enum AmtaKind {
        V5,
        V4,
    }

    struct SynthEntry<'a> {
        name: &'a str,
        crc: u32,
        amta: AmtaKind,
        /// Optional raw wave tag override (`b"FWAV"`, `b"FSTP"`, or `None` for normal BWAV)
        wave_tag: Option<&'a [u8; 4]>,
        /// Optional `0xFFFFFFFF` wave offset
        no_wave: bool,
    }

    fn push_u16(out: &mut Vec<u8>, v: u16, endian: Endian) {
        match endian {
            Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
            Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        }
    }

    fn push_u32(out: &mut Vec<u8>, v: u32, endian: Endian) {
        match endian {
            Endian::Little => out.extend_from_slice(&v.to_le_bytes()),
            Endian::Big => out.extend_from_slice(&v.to_be_bytes()),
        }
    }

    fn push_bom(out: &mut Vec<u8>, endian: Endian) {
        match endian {
            Endian::Little => out.extend_from_slice(&[0xFF, 0xFE]),
            Endian::Big => out.extend_from_slice(&[0xFE, 0xFF]),
        }
    }

    fn build_amta_v5(name: &str, endian: Endian) -> Vec<u8> {
        // Minimal AMTA v5 layout matching n3 (0x00 magic, 0x04 BOM, 0x06 ver, 0x08 size, 0x24 rel off).
        let mut buf = Vec::new();
        buf.extend_from_slice(b"AMTA");
        push_bom(&mut buf, endian);
        push_u16(&mut buf, 0x0500, endian);
        push_u32(&mut buf, 0, endian); // size placeholder
        buf.resize(0x24, 0);
        // String placed at 0x48 (rel_off = 0x24), matching ACNH v5 layout.
        push_u32(&mut buf, 0x24, endian);
        buf.resize(0x48, 0);
        buf.extend_from_slice(name.as_bytes());
        buf.push(0);
        while !buf.len().is_multiple_of(4) {
            buf.push(0);
        }
        let sz = (buf.len() as u32).to_le_bytes();
        let sz_be = (buf.len() as u32).to_be_bytes();
        buf[0x08..0x0C].copy_from_slice(match endian {
            Endian::Little => &sz,
            Endian::Big => &sz_be,
        });
        buf
    }

    fn build_amta_v4(name: &str, endian: Endian) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"AMTA");
        push_bom(&mut buf, endian);
        push_u16(&mut buf, 0x0400, endian);
        push_u32(&mut buf, 0, endian); // size placeholder
        let data_off = 0x1Cu32;
        let data_size = 12u32; // header 8 + body 4
        let strg_off = data_off + data_size;
        push_u32(&mut buf, data_off, endian);
        push_u32(&mut buf, data_off, endian); // MARK (unused)
        push_u32(&mut buf, data_off, endian); // EXT_ (unused)
        push_u32(&mut buf, strg_off, endian);

        // DATA chunk
        buf.extend_from_slice(b"DATA");
        push_u32(&mut buf, 4, endian); // body size
        push_u32(&mut buf, 2, endian); // name offset inside STRG body (past "xx")

        // STRG chunk
        let mut strg_body = Vec::new();
        strg_body.extend_from_slice(b"x\0");
        strg_body.extend_from_slice(name.as_bytes());
        strg_body.push(0);
        while !strg_body.len().is_multiple_of(4) {
            strg_body.push(0);
        }
        buf.extend_from_slice(b"STRG");
        push_u32(&mut buf, strg_body.len() as u32, endian);
        buf.extend_from_slice(&strg_body);

        let sz_bytes = match endian {
            Endian::Little => (buf.len() as u32).to_le_bytes(),
            Endian::Big => (buf.len() as u32).to_be_bytes(),
        };
        buf[0x08..0x0C].copy_from_slice(&sz_bytes);
        buf
    }

    fn build_bwav_head(crc: u32, endian: Endian) -> Vec<u8> {
        let mut buf = Vec::with_capacity(0x80);
        buf.extend_from_slice(b"BWAV");
        push_bom(&mut buf, endian);
        push_u16(&mut buf, 0x0001, endian);
        push_u32(&mut buf, crc, endian);
        push_u16(&mut buf, 1, endian); // prefetch flag
        push_u16(&mut buf, 1, endian); // 1 channel
        buf.resize(0x80, 0xAA); // 64-byte aligned sample start at 0x80
        buf
    }

    fn build_synth_bars(entries: &[SynthEntry<'_>], endian: Endian) -> Vec<u8> {
        let count = entries.len();
        let crc_table_off = 0x10usize;
        let offset_table_off = crc_table_off + count * 4;
        let payload_start = offset_table_off + count * 8;

        let mut buf = vec![0u8; payload_start];
        buf[0..4].copy_from_slice(b"BARS");
        let mut bom = Vec::new();
        push_bom(&mut bom, endian);
        buf[0x08..0x0A].copy_from_slice(&bom);
        let ver = match endian {
            Endian::Little => 0x0101u16.to_le_bytes(),
            Endian::Big => 0x0101u16.to_be_bytes(),
        };
        buf[0x0A..0x0C].copy_from_slice(&ver);
        let cnt = match endian {
            Endian::Little => (count as u32).to_le_bytes(),
            Endian::Big => (count as u32).to_be_bytes(),
        };
        buf[0x0C..0x10].copy_from_slice(&cnt);

        for (i, e) in entries.iter().enumerate() {
            // Simple deterministic name hash for the sorted-CRC slot (not queried by SoundTable).
            let name_hash = 0x1000u32 + (i as u32) * 0x100;
            let h_bytes = match endian {
                Endian::Little => name_hash.to_le_bytes(),
                Endian::Big => name_hash.to_be_bytes(),
            };
            buf[crc_table_off + i * 4..crc_table_off + i * 4 + 4].copy_from_slice(&h_bytes);

            let amta_off = buf.len() as u32;
            let amta_bytes = match e.amta {
                AmtaKind::V5 => build_amta_v5(e.name, endian),
                AmtaKind::V4 => build_amta_v4(e.name, endian),
            };
            buf.extend_from_slice(&amta_bytes);

            let wave_off = if e.no_wave {
                u32::MAX
            } else {
                while !buf.len().is_multiple_of(64) {
                    buf.push(0);
                }
                let off = buf.len() as u32;
                if let Some(tag) = e.wave_tag {
                    let mut w = vec![0u8; 32];
                    w[0..4].copy_from_slice(tag);
                    buf.extend_from_slice(&w);
                } else {
                    buf.extend_from_slice(&build_bwav_head(e.crc, endian));
                }
                off
            };

            let off_pos = offset_table_off + i * 8;
            let a_bytes = match endian {
                Endian::Little => amta_off.to_le_bytes(),
                Endian::Big => amta_off.to_be_bytes(),
            };
            let w_bytes = match endian {
                Endian::Little => wave_off.to_le_bytes(),
                Endian::Big => wave_off.to_be_bytes(),
            };
            buf[off_pos..off_pos + 4].copy_from_slice(&a_bytes);
            buf[off_pos + 4..off_pos + 8].copy_from_slice(&w_bytes);
        }

        let total = buf.len() as u32;
        let t_bytes = match endian {
            Endian::Little => total.to_le_bytes(),
            Endian::Big => total.to_be_bytes(),
        };
        buf[0x04..0x08].copy_from_slice(&t_bytes);
        buf
    }

    #[test]
    fn valid_three_entry_bars_v5_and_v4_classify_and_lookup() {
        let entries = [
            SynthEntry {
                name: "Weapon_Bow_Pull",
                crc: 0xAABB_CC01,
                amta: AmtaKind::V5,
                wave_tag: None,
                no_wave: false,
            },
            SynthEntry {
                name: "Weapon_Bow_BgmPreview",
                crc: 0xAABB_CC02,
                amta: AmtaKind::V4,
                wave_tag: None,
                no_wave: false,
            },
            SynthEntry {
                name: "UI_Menu_Select",
                crc: 0xAABB_CC03,
                amta: AmtaKind::V5,
                wave_tag: None,
                no_wave: false,
            },
        ];
        let bars = build_synth_bars(&entries, Endian::Little);

        let mut tbl = SoundTable::new();
        assert_eq!(tbl.add_bars(&bars).unwrap(), 3);
        let rules = "\
            # comment\n\
            Weapon_ = WEAPON\n\
            Weapon_Bow_Bgm = NONE\n\
            UI_Menu_ = UI\n\
        ";
        assert_eq!(tbl.set_rules(rules), 3);

        assert_eq!(tbl.name_of(0xAABB_CC01), Some("Weapon_Bow_Pull"));
        assert_eq!(tbl.name_of(0xAABB_CC02), Some("Weapon_Bow_BgmPreview"));
        assert_eq!(tbl.name_of(0xAABB_CC03), Some("UI_Menu_Select"));
        assert_eq!(tbl.name_of(0xDEAD_BEEF), None);

        assert_eq!(
            tbl.classify_wave(&build_bwav_head(0xAABB_CC01, Endian::Little)),
            SoundClass::Weapon
        );
        // Longest prefix wins: Weapon_Bow_Bgm=NONE overrides Weapon_=WEAPON.
        assert_eq!(
            tbl.classify_wave(&build_bwav_head(0xAABB_CC02, Endian::Little)),
            SoundClass::None
        );
        assert_eq!(
            tbl.classify_wave(&build_bwav_head(0xAABB_CC03, Endian::Little)),
            SoundClass::Ui
        );
        // Unknown CRC -> None
        assert_eq!(
            tbl.classify_wave(&build_bwav_head(0x1122_3344, Endian::Little)),
            SoundClass::None
        );
        // Truncated or bad BWAV -> None
        assert_eq!(tbl.classify_wave(b"BWAV\xFF\xFE"), SoundClass::None);
        assert_eq!(tbl.classify_wave(b"NOPE000000000000"), SoundClass::None);
    }

    #[test]
    fn big_endian_and_many_to_one_keeps_first_name_and_skips_legacy_waves() {
        let entries = [
            SynthEntry {
                name: "Device_Pad_Ping",
                crc: 0x0102_0304,
                amta: AmtaKind::V5,
                wave_tag: None,
                no_wave: false,
            },
            SynthEntry {
                name: "Env_Rain_Alias",
                crc: 0x0102_0304, // shares BWAV with first entry
                amta: AmtaKind::V4,
                wave_tag: None,
                no_wave: false,
            },
            SynthEntry {
                name: "Legacy_Fwav",
                crc: 0x5555_5555,
                amta: AmtaKind::V4,
                wave_tag: Some(b"FWAV"),
                no_wave: false,
            },
            SynthEntry {
                name: "External_Stream",
                crc: 0x6666_6666,
                amta: AmtaKind::V5,
                wave_tag: None,
                no_wave: true,
            },
        ];
        let bars = build_synth_bars(&entries, Endian::Big);
        let mut tbl = SoundTable::new();
        assert_eq!(tbl.add_bars(&bars).unwrap(), 1);
        assert_eq!(tbl.name_of(0x0102_0304), Some("Device_Pad_Ping"));
        assert_eq!(tbl.name_of(0x5555_5555), None);
        assert_eq!(tbl.name_of(0x6666_6666), None);

        tbl.set_rules("Device_=DEVICE\nEnv_=ENV\n");
        assert_eq!(
            tbl.classify_wave(&build_bwav_head(0x0102_0304, Endian::Big)),
            SoundClass::Device
        );

        // Adding another BARS file accumulates new CRCs without overwriting existing ones.
        let second = build_synth_bars(
            &[
                SynthEntry {
                    name: "Other_NewName",
                    crc: 0x0102_0304,
                    amta: AmtaKind::V5,
                    wave_tag: None,
                    no_wave: false,
                },
                SynthEntry {
                    name: "Alert_LowHp",
                    crc: 0x9988_7766,
                    amta: AmtaKind::V5,
                    wave_tag: None,
                    no_wave: false,
                },
            ],
            Endian::Little,
        );
        assert_eq!(tbl.add_bars(&second).unwrap(), 1);
        assert_eq!(tbl.name_of(0x0102_0304), Some("Device_Pad_Ping"));
        assert_eq!(tbl.name_of(0x9988_7766), Some("Alert_LowHp"));
    }

    #[test]
    fn malformed_bars_returns_error_without_panic_or_mutation() {
        let valid = build_synth_bars(
            &[SynthEntry {
                name: "Hit_Parry",
                crc: 0x4242_4242,
                amta: AmtaKind::V5,
                wave_tag: None,
                no_wave: false,
            }],
            Endian::Little,
        );
        let mut tbl = SoundTable::new();
        assert_eq!(tbl.add_bars(&valid).unwrap(), 1);

        // 1. Truncated
        assert_eq!(tbl.add_bars(&valid[..10]), Err(BarsError::Truncated));
        assert_eq!(
            tbl.add_bars(&valid[..valid.len() - 4]),
            Err(BarsError::Truncated)
        );

        // 2. Wrong magic
        let mut bad_magic = valid.clone();
        bad_magic[0..4].copy_from_slice(b"NOPE");
        assert_eq!(tbl.add_bars(&bad_magic), Err(BarsError::InvalidMagic));

        // 3. Invalid BOM
        let mut bad_bom = valid.clone();
        bad_bom[0x08..0x0A].copy_from_slice(&[0x12, 0x34]);
        assert_eq!(tbl.add_bars(&bad_bom), Err(BarsError::InvalidBom));

        // 4. Unsupported BARS version
        let mut bad_ver = valid.clone();
        bad_ver[0x0A..0x0C].copy_from_slice(&0x0200u16.to_le_bytes());
        assert_eq!(tbl.add_bars(&bad_ver), Err(BarsError::UnsupportedVersion));

        // 5. Out-of-bounds offset in offset table
        let mut oob = valid.clone();
        let off_pos = 0x10 + 4; // entry 0 amta_off
        oob[off_pos..off_pos + 4].copy_from_slice(&0x00FF_FFFFu32.to_le_bytes());
        assert_eq!(tbl.add_bars(&oob), Err(BarsError::OutOfBounds));

        // 6. Count overflow
        let mut huge_count = valid.clone();
        huge_count[0x0C..0x10].copy_from_slice(&0x4000_0000u32.to_le_bytes());
        assert!(tbl.add_bars(&huge_count).is_err());

        // Existing valid entry remained intact after failed calls.
        assert_eq!(tbl.name_of(0x4242_4242), Some("Hit_Parry"));
    }

    #[test]
    fn deterministic_fuzz_1000_random_inputs_never_panic() {
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next_u64 = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };

        let base_valid = build_synth_bars(
            &[
                SynthEntry {
                    name: "Hit_Sword",
                    crc: 0x1111_2222,
                    amta: AmtaKind::V5,
                    wave_tag: None,
                    no_wave: false,
                },
                SynthEntry {
                    name: "Pickup_Coin",
                    crc: 0x3333_4444,
                    amta: AmtaKind::V4,
                    wave_tag: None,
                    no_wave: false,
                },
            ],
            Endian::Little,
        );

        let mut tbl = SoundTable::new();
        tbl.set_rules("Hit_=HIT\nPickup_=PICKUP\n");

        for i in 0..1000usize {
            let buf = if i % 4 == 0 {
                // Mutate valid BARS bytes to hit deeper offset/AMTA/BWAV validation branches.
                let mut m = base_valid.clone();
                let mut flips = ((next_u64() % 6) + 1) as usize;
                while flips > 0 {
                    let pos = (next_u64() as usize) % m.len();
                    m[pos] = (next_u64() & 0xFF) as u8;
                    flips -= 1;
                }
                m
            } else {
                let len = (next_u64() as usize) % 513;
                let mut r = Vec::with_capacity(len);
                for _ in 0..len {
                    r.push((next_u64() & 0xFF) as u8);
                }
                if len >= 4 && i % 5 == 0 {
                    r[0..4].copy_from_slice(b"BARS");
                }
                r
            };

            let mut scratch_tbl = SoundTable::new();
            let _ = scratch_tbl.add_bars(&buf);
            let _ = tbl.classify_wave(&buf);
        }
    }
}
