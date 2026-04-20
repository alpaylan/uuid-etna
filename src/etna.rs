//! ETNA framework-neutral property functions for the uuid crate.
//!
//! Each `property_<name>` is a pure function taking concrete, owned inputs
//! and returning `PropertyResult`. Framework adapters in `src/bin/etna.rs`
//! and witness tests in `tests/etna_witnesses.rs` all call these functions
//! directly.

#![allow(missing_docs)]

use crate::std::format;
use crate::std::string::String;
use crate::{Builder, Uuid, Version};

#[derive(Debug)]
pub enum PropertyResult {
    Pass,
    Fail(String),
    Discard,
}

/// Invariant: `Uuid::from_fields_le(d1, d2, d3, &d4).to_fields_le()` returns
/// exactly `(d1, d2, d3, &d4)`.
///
/// Bug this catches:
/// - `to_fields_le_byte_swap_0a096d4_1`: the pre-fix `to_fields_le`
///   computed `d2` as `u16::from(bytes[5]) << 8 | u16::from(bytes[5])` —
///   using byte 5 in both halves. Our mutation swaps the `bytes[4]` reference
///   in the fixed code for `bytes[5]`, reproducing the original defect. Any
///   `d2` whose low and high bytes differ exposes the bug after round-trip.
pub fn property_from_to_fields_le_roundtrip(
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
) -> PropertyResult {
    let uuid = Uuid::from_fields_le(d1, d2, d3, &d4);
    let (r1, r2, r3, r4) = uuid.to_fields_le();
    if r1 != d1 || r2 != d2 || r3 != d3 || r4 != &d4 {
        return PropertyResult::Fail(format!(
            "roundtrip mismatch: in=({:#x},{:#x},{:#x},{:?}) out=({:#x},{:#x},{:#x},{:?})",
            d1, d2, d3, d4, r1, r2, r3, r4
        ));
    }
    PropertyResult::Pass
}

/// Invariant: `Builder::from_unix_timestamp_millis(millis, &bytes)` produces
/// a Uuid whose layout matches RFC 9562 §5.7:
///   - bytes[0..6]  = millis big-endian (48-bit)
///   - bytes[6] top nibble = 0x7 (version)
///   - bytes[6] low nibble = bytes[0] & 0x0F (high 4 bits of `rand_a`)
///   - bytes[7]              = counter_random_bytes[1] (low 8 bits of `rand_a`)
///   - bytes[8] top 2 bits = 0b10 (variant)
///   - bytes[8] low 6 bits = counter_random_bytes[2] & 0x3F
///   - bytes[9..16]          = counter_random_bytes[3..10]
///
/// Bug this catches:
/// - `v7_random_bytes_order_3af4733_1`: the pre-fix
///   `encode_unix_timestamp_millis` swapped `counter_random_bytes[0]` and
///   `counter_random_bytes[1]` when packing `rand_a`. The mutation
///   re-introduces that swap. Any input where those two bytes differ fails
///   the byte-7 check.
pub fn property_v7_encode_byte_layout(
    millis: u64,
    bytes: [u8; 10],
) -> PropertyResult {
    // v7 only uses the low 48 bits of `millis`
    let millis = millis & 0x0000_FFFF_FFFF_FFFF;

    let uuid = Builder::from_unix_timestamp_millis(millis, &bytes).into_uuid();
    let ub = uuid.as_bytes();

    let m0 = (millis >> 40) as u8;
    let m1 = (millis >> 32) as u8;
    let m2 = (millis >> 24) as u8;
    let m3 = (millis >> 16) as u8;
    let m4 = (millis >> 8) as u8;
    let m5 = millis as u8;

    if ub[0] != m0 || ub[1] != m1 || ub[2] != m2 || ub[3] != m3 || ub[4] != m4 || ub[5] != m5 {
        return PropertyResult::Fail(format!(
            "millis mismatch: expected {:02x?}, got {:02x?}",
            [m0, m1, m2, m3, m4, m5],
            &ub[0..6]
        ));
    }
    if ub[6] & 0xF0 != 0x70 {
        return PropertyResult::Fail(format!(
            "version nibble wrong: got 0x{:02x}",
            ub[6]
        ));
    }
    if (ub[6] & 0x0F) != (bytes[0] & 0x0F) {
        return PropertyResult::Fail(format!(
            "rand_a high nibble mismatch: expected 0x{:x}, got 0x{:x}",
            bytes[0] & 0x0F,
            ub[6] & 0x0F
        ));
    }
    if ub[7] != bytes[1] {
        return PropertyResult::Fail(format!(
            "rand_a low byte mismatch: expected 0x{:02x}, got 0x{:02x}",
            bytes[1], ub[7]
        ));
    }
    if ub[8] & 0xC0 != 0x80 {
        return PropertyResult::Fail(format!(
            "variant bits wrong: got 0x{:02x}",
            ub[8]
        ));
    }
    if (ub[8] & 0x3F) != (bytes[2] & 0x3F) {
        return PropertyResult::Fail(format!(
            "rand_b high 6 bits mismatch: expected 0x{:02x}, got 0x{:02x}",
            bytes[2] & 0x3F,
            ub[8] & 0x3F
        ));
    }
    for i in 3..10 {
        if ub[6 + i] != bytes[i] {
            return PropertyResult::Fail(format!(
                "rand_b byte {} mismatch: expected 0x{:02x}, got 0x{:02x}",
                i,
                bytes[i],
                ub[6 + i]
            ));
        }
    }
    PropertyResult::Pass
}

/// Invariant: `Uuid::get_version()` returns `Some(Version::Max)` iff the Uuid
/// is the all-ones sentinel (`Uuid::max()`). Any other Uuid whose version
/// nibble happens to be `0xF` must NOT report `Version::Max`.
///
/// Bug this catches:
/// - `version_max_guard_0ed83cf_1`: the pre-fix `get_version` matched
///   `0xf => Some(Version::Max)` unconditionally. Our mutation removes the
///   `if self.is_max()` guard, so any UUID with version nibble 0xF gets
///   mis-reported as `Version::Max`. The property exposes this with any
///   non-max byte layout whose version nibble is 0xF.
pub fn property_version_max_requires_all_ones(bytes: [u8; 16]) -> PropertyResult {
    // Force the version nibble to 0xF so `get_version`'s `0xf` arm is hit.
    let mut bytes = bytes;
    bytes[6] = 0xF0 | (bytes[6] & 0x0F);

    let uuid = Uuid::from_bytes(bytes);
    let is_max = bytes.iter().all(|b| *b == 0xFF);
    let version = uuid.get_version();

    if is_max {
        if version != Some(Version::Max) {
            return PropertyResult::Fail(format!(
                "max uuid should report Version::Max, got {:?}",
                version
            ));
        }
    } else if version == Some(Version::Max) {
        return PropertyResult::Fail(format!(
            "non-max uuid reported Version::Max: bytes={:02x?}",
            bytes
        ));
    }
    PropertyResult::Pass
}
