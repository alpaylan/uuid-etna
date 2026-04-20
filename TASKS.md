# uuid — ETNA Tasks

Total tasks: 12

ETNA tasks are **mutation/property/witness triplets**. Each row below is one runnable task.

## Task Index

| Task | Variant | Framework | Property | Witness | Command |
|------|---------|-----------|----------|---------|---------|
| 001  | `to_fields_le_byte_swap_0a096d4_1` | proptest    | `property_from_to_fields_le_roundtrip`    | `witness_from_to_fields_le_roundtrip_case_byte_mismatch`       | `cargo run --release --features v7 --bin etna -- proptest FromToFieldsLeRoundtrip` |
| 002  | `to_fields_le_byte_swap_0a096d4_1` | quickcheck  | `property_from_to_fields_le_roundtrip`    | `witness_from_to_fields_le_roundtrip_case_byte_mismatch`       | `cargo run --release --features v7 --bin etna -- quickcheck FromToFieldsLeRoundtrip` |
| 003  | `to_fields_le_byte_swap_0a096d4_1` | crabcheck   | `property_from_to_fields_le_roundtrip`    | `witness_from_to_fields_le_roundtrip_case_byte_mismatch`       | `cargo run --release --features v7 --bin etna -- crabcheck FromToFieldsLeRoundtrip` |
| 004  | `to_fields_le_byte_swap_0a096d4_1` | hegel       | `property_from_to_fields_le_roundtrip`    | `witness_from_to_fields_le_roundtrip_case_byte_mismatch`       | `cargo run --release --features v7 --bin etna -- hegel FromToFieldsLeRoundtrip` |
| 005  | `v7_random_bytes_order_3af4733_1`  | proptest    | `property_v7_encode_byte_layout`          | `witness_v7_encode_byte_layout_case_byte_swap`                 | `cargo run --release --features v7 --bin etna -- proptest V7EncodeByteLayout` |
| 006  | `v7_random_bytes_order_3af4733_1`  | quickcheck  | `property_v7_encode_byte_layout`          | `witness_v7_encode_byte_layout_case_byte_swap`                 | `cargo run --release --features v7 --bin etna -- quickcheck V7EncodeByteLayout` |
| 007  | `v7_random_bytes_order_3af4733_1`  | crabcheck   | `property_v7_encode_byte_layout`          | `witness_v7_encode_byte_layout_case_byte_swap`                 | `cargo run --release --features v7 --bin etna -- crabcheck V7EncodeByteLayout` |
| 008  | `v7_random_bytes_order_3af4733_1`  | hegel       | `property_v7_encode_byte_layout`          | `witness_v7_encode_byte_layout_case_byte_swap`                 | `cargo run --release --features v7 --bin etna -- hegel V7EncodeByteLayout` |
| 009  | `version_max_guard_0ed83cf_1`      | proptest    | `property_version_max_requires_all_ones`  | `witness_version_max_requires_all_ones_case_version_nibble_only` | `cargo run --release --features v7 --bin etna -- proptest VersionMaxRequiresAllOnes` |
| 010  | `version_max_guard_0ed83cf_1`      | quickcheck  | `property_version_max_requires_all_ones`  | `witness_version_max_requires_all_ones_case_version_nibble_only` | `cargo run --release --features v7 --bin etna -- quickcheck VersionMaxRequiresAllOnes` |
| 011  | `version_max_guard_0ed83cf_1`      | crabcheck   | `property_version_max_requires_all_ones`  | `witness_version_max_requires_all_ones_case_version_nibble_only` | `cargo run --release --features v7 --bin etna -- crabcheck VersionMaxRequiresAllOnes` |
| 012  | `version_max_guard_0ed83cf_1`      | hegel       | `property_version_max_requires_all_ones`  | `witness_version_max_requires_all_ones_case_version_nibble_only` | `cargo run --release --features v7 --bin etna -- hegel VersionMaxRequiresAllOnes` |

## Witness catalog

Each witness is a deterministic concrete test. Base build: passes. Variant-active build: fails.

- `witness_from_to_fields_le_roundtrip_case_byte_mismatch` — `d1=0xa1a2a3a4, d2=0x2211, d3=0xc1c2, d4=[0x10,0x20,0x30,0x40,0x50,0x60,0x70,0x80]` → roundtrip must return the same fields; the byte-swap mutation returns `d2=0x2222` instead of `0x2211`.
- `witness_v7_encode_byte_layout_case_byte_swap` — `millis=0x0000_0123_4567_89AB, bytes=[0xAA,0xBB,0x3F,...]` → output byte 7 must equal `bytes[1]` (`0xBB`); the swap mutation produces `0xAA` instead.
- `witness_version_max_requires_all_ones_case_version_nibble_only` — `bytes` with version nibble forced to `0xF` but the UUID is not all-ones; `get_version()` must not be `Some(Version::Max)`. The unguarded mutation reports `Max` anyway.
