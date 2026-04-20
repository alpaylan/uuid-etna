# uuid — Injected Bugs

Total mutations: 3

## Bug Index

| # | Name | Variant | File | Injection | Fix Commit |
|---|------|---------|------|-----------|------------|
| 1 | `to_fields_le byte swap` | `to_fields_le_byte_swap_0a096d4_1` | `patches/to_fields_le_byte_swap_0a096d4_1.patch` | `patch` | `0a096d4fb752c71ad8528f3e167e9afd58b4217e` |
| 2 | `v7 encode random byte order` | `v7_random_bytes_order_3af4733_1` | `patches/v7_random_bytes_order_3af4733_1.patch` | `patch` | `3af4733e60f956bd8673b419d3a9e83fcd0a0b8e` |
| 3 | `Version::Max guard on get_version` | `version_max_guard_0ed83cf_1` | `patches/version_max_guard_0ed83cf_1.patch` | `patch` | `0ed83cf517a34e28f348811ffabf933b694bc901` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `to_fields_le_byte_swap_0a096d4_1` | `property_from_to_fields_le_roundtrip` | `witness_from_to_fields_le_roundtrip_case_byte_mismatch` |
| `v7_random_bytes_order_3af4733_1` | `property_v7_encode_byte_layout` | `witness_v7_encode_byte_layout_case_byte_swap` |
| `version_max_guard_0ed83cf_1` | `property_version_max_requires_all_ones` | `witness_version_max_requires_all_ones_case_version_nibble_only` |

## Framework Coverage

| Property | proptest | quickcheck | crabcheck | hegel |
|----------|---------:|-----------:|----------:|------:|
| `property_from_to_fields_le_roundtrip` | ✓ | ✓ | ✓ | ✓ |
| `property_v7_encode_byte_layout` | ✓ | ✓ | ✓ | ✓ |
| `property_version_max_requires_all_ones` | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. to_fields_le byte swap

- **Variant**: `to_fields_le_byte_swap_0a096d4_1`
- **Location**: `patches/to_fields_le_byte_swap_0a096d4_1.patch`
- **Property**: `property_from_to_fields_le_roundtrip`
- **Witness(es)**: `witness_from_to_fields_le_roundtrip_case_byte_mismatch`
- **Fix commit**: `0a096d4fb752c71ad8528f3e167e9afd58b4217e` — `fix to_fields_le byte index`
- **Invariant violated**: `Uuid::from_fields_le(d1, d2, d3, &d4).to_fields_le()` must round-trip to the original `(d1, d2, d3, &d4)`.
- **How the mutation triggers**: In `Uuid::to_fields_le`, replaces `as_bytes()[4]` with `as_bytes()[5]` when assembling `d2`'s low byte, so both halves of `d2` are read from byte 5.

### 2. v7 encode random byte order

- **Variant**: `v7_random_bytes_order_3af4733_1`
- **Location**: `patches/v7_random_bytes_order_3af4733_1.patch`
- **Property**: `property_v7_encode_byte_layout`
- **Witness(es)**: `witness_v7_encode_byte_layout_case_byte_swap`
- **Fix commit**: `3af4733e60f956bd8673b419d3a9e83fcd0a0b8e` — `fix: keep the order when filling random bytes`
- **Invariant violated**: `Builder::from_unix_timestamp_millis(millis, &bytes)` must produce a UUID whose byte layout matches RFC 9562 §5.7 — in particular `ub[7] == bytes[1]` and `(ub[6] & 0x0F) == (bytes[0] & 0x0F)`.
- **How the mutation triggers**: In `timestamp::encode_unix_timestamp_millis`, swaps `counter_random_bytes[0]` and `counter_random_bytes[1]` when assembling `counter_random_version`, so the two bytes land in the wrong nibble/byte of the v7 UUID.

### 3. Version::Max guard on get_version

- **Variant**: `version_max_guard_0ed83cf_1`
- **Location**: `patches/version_max_guard_0ed83cf_1.patch`
- **Property**: `property_version_max_requires_all_ones`
- **Witness(es)**: `witness_version_max_requires_all_ones_case_version_nibble_only`
- **Fix commit**: `0ed83cf517a34e28f348811ffabf933b694bc901` — `fix up a few bugs in timestamp related code`
- **Invariant violated**: `Uuid::get_version()` returns `Some(Version::Max)` **iff** the UUID is the all-ones sentinel. No other UUID with version nibble `0xF` may be reported as `Version::Max`.
- **How the mutation triggers**: In `Uuid::get_version`, drops the `if self.is_max()` guard on the `0xf` match arm, so any UUID whose version nibble is `0xF` is classified as `Version::Max` regardless of the other bytes.
