# Monograph 01: HD Rumble Packet Format & Physical Calibration

This monograph details the packet structure, channel bitfields, frequency encoding formulas, and amplitude lookup table used by Nintendo Switch HD Rumble (Linear Resonant Actuators).

---

## 1. Subcommand 0x10 Packet Structure

Nintendo Switch controllers receive vibration data via HID Output Reports containing Subcommand `0x10` (Rumble and Subcommand). A dedicated rumble packet spans 10 bytes:

```
Byte Offset | Field Description
------------+---------------------------------------------------
0x00        | Subcommand ID (0x10)
0x01        | Subcommand packet sequence counter (counter & 0x0F)
0x02..0x05  | Left Channel Encoded Rumble Word (4 bytes: L0, L1, L2, L3)
0x06..0x09  | Right Channel Encoded Rumble Word (4 bytes: R0, R1, R2, R3)
```

### The Neutral Stop Packet

When vibration halts or when resetting actuators to idle state, the controller must be sent the canonical neutral packet:

```
[0x10, counter & 0x0F, 0x00, 0x01, 0x40, 0x40, 0x00, 0x01, 0x40, 0x40]
```

Where `0x00, 0x01, 0x40, 0x40` represents zero amplitude at default neutral center frequencies (160 Hz low band, 320 Hz high band).

---

## 2. Standard 4-Byte Channel Encoding

Each physical channel (Left or Right actuator) is driven by two resonant bands:
1. **Low Frequency Band (LF)**: Resonates primarily between 40.0 Hz and 640.0 Hz.
2. **High Frequency Band (HF)**: Resonates primarily between 80.0 Hz and 1250.0 Hz.

The 4 bytes $(B_0, B_1, B_2, B_3)$ packing these dual-band parameters are structured as follows:

```
Byte 0: [ HF_Freq[7:0]                                              ]
Byte 1: [ HF_Amp[6:0]                      | (HF_Freq[8] ? 1 : 0)   ]
Byte 2: [ LF_Freq[6:0]                     | LF_Amp[6]              ]
Byte 3: [ (LF_Amp[5:0] << 1) | (LF_Freq[7] ? 0x80 : 0)             ]
```

### Frequency Encoding Formulas

Let $f_{\text{raw}}$ be the target frequency in Hz clamped to $[40.0, 1250.0]$.

1. **High-Band Frequency Code ($HF_{\text{freq}}$)**:
   $$HF_{\text{code}} = \text{round}\left( \log_2\left(\frac{f_{\text{high}}}{10.0}\right) \times 32.0 \right)$$
   Clamped to $[0x0004, 0x01FC]$. The 8-bit encoded value is:
   $$HF_{\text{enc}} = (HF_{\text{code}} - 0x60) \ll 2$$

2. **Low-Band Frequency Code ($LF_{\text{freq}}$)**:
   $$LF_{\text{code}} = \text{round}\left( \log_2\left(\frac{f_{\text{low}}}{10.0}\right) \times 32.0 \right)$$
   Clamped to $[0x0001, 0x007F]$. The 8-bit encoded value is:
   $$LF_{\text{enc}} = LF_{\text{code}} - 0x40$$

---

## 3. dekuNukem 101-Threshold Amplitude Table

Amplitude conversion from normalized float $[0.0, 1.0]$ to the 7-bit hardware register uses dekuNukem's reverse-engineered 101-entry non-linear power curve.

Normalized input amplitude $a \in [0.0, 1.0]$ is scaled to an unsigned 16-bit integer $v = \text{round}(a \times 65535.0)$. The table index $[0, 100]$ is found by binary search:

```rust
pub const HD_AMP_THRESHOLDS: [u16; 101] = [
    0, 514, 775, 921, 1096, 1303, 1550, 1843, 2192, 2606, 3100, 3686, 4383, 5213, 6199, 7372, 7698,
    8039, 8395, 8767, 9155, 9560, 9984, 10426, 10887, 11369, 11873, 12398, 12947, 13520, 14119,
    14744, 15067, 15397, 15734, 16079, 16431, 16790, 17158, 17534, 17918, 18310, 18711, 19121,
    19540, 19967, 20405, 20851, 21308, 21775, 22251, 22739, 23236, 23745, 24265, 24797, 25340,
    25894, 26462, 27041, 27633, 28238, 28856, 29488, 30134, 30794, 31468, 32157, 32861, 33581,
    34316, 35068, 35836, 36620, 37422, 38242, 39079, 39935, 40809, 41703, 42616, 43549, 44503,
    45477, 46473, 47491, 48531, 49593, 50679, 51789, 52923, 54082, 55266, 56476, 57713, 58977,
    60268, 61588, 62936, 64315, 65535,
];
```

### Table Invariant Guardrail

To guarantee calibration stability across compiler targets and toolchains, `tests/guardrails.rs` locks these invariants:
- `HD_AMP_THRESHOLDS.len() == 101`
- `HD_AMP_THRESHOLDS[0] == 0`
- `HD_AMP_THRESHOLDS[100] == 65535` (scaled value)
- The sum of all elements evaluates to exactly:
  $$\sum_{i=0}^{100} T_i = 2,595,520$$
