# uuid — Injected Bugs

ETNA workload for the Rust `uuid` crate. Each variant re-introduces one
historical bug-fix into a fresh patched branch and pairs it with a
framework-neutral property, four PBT adapters, and a deterministic
witness test.

Total mutations: 3

## Bug Index

| # | Variant | Name | Location | Injection | Fix Commit |
|---|---------|------|----------|-----------|------------|
| 1 | `to_fields_le_byte_swap_0a096d4_1` | `to_fields_le_byte_swap` | `src/lib.rs` | `patch` | `0a096d4fb752c71ad8528f3e167e9afd58b4217e` |
| 2 | `v7_random_bytes_order_3af4733_1` | `v7_random_bytes_order` | `src/timestamp.rs` | `patch` | `3af4733e60f956bd8673b419d3a9e83fcd0a0b8e` |
| 3 | `version_max_guard_0ed83cf_1` | `version_max_guard` | `src/lib.rs` | `patch` | `0ed83cf517a34e28f348811ffabf933b694bc901` |

## Property Mapping

| Variant | Property | Witness(es) |
|---------|----------|-------------|
| `to_fields_le_byte_swap_0a096d4_1` | `FromToFieldsLeRoundtrip` | `witness_from_to_fields_le_roundtrip_case_byte_mismatch` |
| `v7_random_bytes_order_3af4733_1` | `V7EncodeByteLayout` | `witness_v7_encode_byte_layout_case_byte_swap` |
| `version_max_guard_0ed83cf_1` | `VersionMaxRequiresAllOnes` | `witness_version_max_requires_all_ones_case_version_nibble_only` |

## Framework Coverage

| Property | proptest | quickcheck | crabcheck | hegel |
|----------|---------:|-----------:|----------:|------:|
| `FromToFieldsLeRoundtrip` | ✓ | ✓ | ✓ | ✓ |
| `V7EncodeByteLayout` | ✓ | ✓ | ✓ | ✓ |
| `VersionMaxRequiresAllOnes` | ✓ | ✓ | ✓ | ✓ |

## Bug Details

### 1. to_fields_le_byte_swap

- **Variant**: `to_fields_le_byte_swap_0a096d4_1`
- **Location**: `src/lib.rs`
- **Property**: `FromToFieldsLeRoundtrip`
- **Witness(es)**:
  - `witness_from_to_fields_le_roundtrip_case_byte_mismatch`
- **Source**: fix to_fields_le byte index
  > `Uuid::to_fields_le` read both halves of `d2` from byte 5 instead of bytes 4 and 5, so the accessor did not invert `from_fields_le` and the round-trip dropped half the bytes.
- **Fix commit**: `0a096d4fb752c71ad8528f3e167e9afd58b4217e` — fix to_fields_le byte index
- **Invariant violated**: `Uuid::from_fields_le(d1, d2, d3, &d4).to_fields_le()` must round-trip to the original `(d1, d2, d3, &d4)`.
- **How the mutation triggers**: In `Uuid::to_fields_le`, replaces `as_bytes()[4]` with `as_bytes()[5]` when assembling `d2`'s low byte, so both halves of `d2` are read from byte 5.

### 2. v7_random_bytes_order

- **Variant**: `v7_random_bytes_order_3af4733_1`
- **Location**: `src/timestamp.rs`
- **Property**: `V7EncodeByteLayout`
- **Witness(es)**:
  - `witness_v7_encode_byte_layout_case_byte_swap`
- **Source**: fix: keep the order when filling random bytes
  > `encode_unix_timestamp_millis` swapped `counter_random_bytes[0]` and `[1]` when packing the version/random nibble pair of a v7 UUID, so the bytes ended up in the wrong byte positions relative to RFC 9562 §5.7.
- **Fix commit**: `3af4733e60f956bd8673b419d3a9e83fcd0a0b8e` — fix: keep the order when filling random bytes
- **Invariant violated**: `Builder::from_unix_timestamp_millis(millis, &bytes)` must produce a UUID whose byte layout matches RFC 9562 §5.7 — in particular `ub[7] == bytes[1]` and `(ub[6] & 0x0F) == (bytes[0] & 0x0F)`.
- **How the mutation triggers**: In `timestamp::encode_unix_timestamp_millis`, swaps `counter_random_bytes[0]` and `counter_random_bytes[1]` when assembling `counter_random_version`, so the two bytes land in the wrong nibble/byte of the v7 UUID.

### 3. version_max_guard

- **Variant**: `version_max_guard_0ed83cf_1`
- **Location**: `src/lib.rs`
- **Property**: `VersionMaxRequiresAllOnes`
- **Witness(es)**:
  - `witness_version_max_requires_all_ones_case_version_nibble_only`
- **Source**: fix up a few bugs in timestamp related code
  > `Uuid::get_version`'s `0xf` arm was written without the accompanying `if self.is_max()` guard, so any UUID whose version nibble was `0xF` — even if the other bytes were not all-ones — was reported as `Version::Max` (the RFC 9562 all-ones sentinel).
- **Fix commit**: `0ed83cf517a34e28f348811ffabf933b694bc901` — fix up a few bugs in timestamp related code
- **Invariant violated**: `Uuid::get_version()` returns `Some(Version::Max)` **iff** the UUID is the all-ones sentinel. No other UUID with version nibble `0xF` may be reported as `Version::Max`.
- **How the mutation triggers**: In `Uuid::get_version`, drops the `if self.is_max()` guard on the `0xf` match arm, so any UUID whose version nibble is `0xF` is classified as `Version::Max` regardless of the other bytes.
