# uuid — ETNA Tasks

Total tasks: 12

## Task Index

| Task | Variant | Framework | Property | Witness |
|------|---------|-----------|----------|---------|
| 001 | `to_fields_le_byte_swap_0a096d4_1` | proptest | `FromToFieldsLeRoundtrip` | `witness_from_to_fields_le_roundtrip_case_byte_mismatch` |
| 002 | `to_fields_le_byte_swap_0a096d4_1` | quickcheck | `FromToFieldsLeRoundtrip` | `witness_from_to_fields_le_roundtrip_case_byte_mismatch` |
| 003 | `to_fields_le_byte_swap_0a096d4_1` | crabcheck | `FromToFieldsLeRoundtrip` | `witness_from_to_fields_le_roundtrip_case_byte_mismatch` |
| 004 | `to_fields_le_byte_swap_0a096d4_1` | hegel | `FromToFieldsLeRoundtrip` | `witness_from_to_fields_le_roundtrip_case_byte_mismatch` |
| 005 | `v7_random_bytes_order_3af4733_1` | proptest | `V7EncodeByteLayout` | `witness_v7_encode_byte_layout_case_byte_swap` |
| 006 | `v7_random_bytes_order_3af4733_1` | quickcheck | `V7EncodeByteLayout` | `witness_v7_encode_byte_layout_case_byte_swap` |
| 007 | `v7_random_bytes_order_3af4733_1` | crabcheck | `V7EncodeByteLayout` | `witness_v7_encode_byte_layout_case_byte_swap` |
| 008 | `v7_random_bytes_order_3af4733_1` | hegel | `V7EncodeByteLayout` | `witness_v7_encode_byte_layout_case_byte_swap` |
| 009 | `version_max_guard_0ed83cf_1` | proptest | `VersionMaxRequiresAllOnes` | `witness_version_max_requires_all_ones_case_version_nibble_only` |
| 010 | `version_max_guard_0ed83cf_1` | quickcheck | `VersionMaxRequiresAllOnes` | `witness_version_max_requires_all_ones_case_version_nibble_only` |
| 011 | `version_max_guard_0ed83cf_1` | crabcheck | `VersionMaxRequiresAllOnes` | `witness_version_max_requires_all_ones_case_version_nibble_only` |
| 012 | `version_max_guard_0ed83cf_1` | hegel | `VersionMaxRequiresAllOnes` | `witness_version_max_requires_all_ones_case_version_nibble_only` |

## Witness Catalog

- `witness_from_to_fields_le_roundtrip_case_byte_mismatch` — base passes, variant fails
- `witness_v7_encode_byte_layout_case_byte_swap` — base passes, variant fails
- `witness_version_max_requires_all_ones_case_version_nibble_only` — base passes, variant fails
