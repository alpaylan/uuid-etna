//! ETNA witness tests — each `witness_<name>_case_<tag>` calls one property
//! function with the exact canonical input embedded in the `etna` replay
//! path (src/bin/etna.rs). On base, every witness passes. On its paired
//! variant branch (patched with the bug), the corresponding witness fails.
//!
//! Keep the inputs here in sync with `canonical_*` in src/bin/etna.rs.

#![cfg(feature = "v7")]

use uuid::etna::{
    property_from_to_fields_le_roundtrip, property_v7_encode_byte_layout,
    property_version_max_requires_all_ones, PropertyResult,
};

fn assert_pass(r: PropertyResult) {
    match r {
        PropertyResult::Pass | PropertyResult::Discard => {}
        PropertyResult::Fail(m) => panic!("property failed: {}", m),
    }
}

/// Triggers `to_fields_le_byte_swap_0a096d4_1`. The d2 low byte (0x11) differs
/// from the high byte (0x22), so the buggy `to_fields_le` returns 0x2222
/// instead of 0x2211 and the round-trip check fires.
#[test]
fn witness_from_to_fields_le_roundtrip_case_byte_mismatch() {
    assert_pass(property_from_to_fields_le_roundtrip(
        0xa1a2a3a4,
        0x2211,
        0xc1c2,
        [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80],
    ));
}

/// Triggers `v7_random_bytes_order_3af4733_1`. `bytes[0] = 0xAA` and
/// `bytes[1] = 0xBB` differ, so the swapped `counter_random_bytes` packing
/// writes `0xAA` into output byte 7 instead of `0xBB` and the layout check
/// fires.
#[test]
fn witness_v7_encode_byte_layout_case_byte_swap() {
    assert_pass(property_v7_encode_byte_layout(
        0x0000_0123_4567_89AB,
        [0xAA, 0xBB, 0x3F, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xCC],
    ));
}

/// Triggers `version_max_guard_0ed83cf_1`. The version nibble is forced to
/// 0xF inside the property, so the buggy (unguarded) `get_version`
/// mis-reports the non-max UUID as `Version::Max`.
#[test]
fn witness_version_max_requires_all_ones_case_version_nibble_only() {
    assert_pass(property_version_max_requires_all_ones([
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xF0, 0x08, 0x80, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
        0x0F, 0x10,
    ]));
}
