// Crabcheck fault-localization runner for uuid. Self-contained.

use std::fmt;

use crabcheck::profiling::quickcheck;
use crabcheck::quickcheck::{Arbitrary, Mutate};
use rand_etna::Rng;
use uuid::etna::{
    property_from_to_fields_le_roundtrip, property_v7_encode_byte_layout,
    property_version_max_requires_all_ones, PropertyResult,
};

// ---------- wrapper types ----------

#[derive(Clone)]
struct RoundtripInput {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}
impl fmt::Debug for RoundtripInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x} {:#x} {:#x} {:?}", self.d1, self.d2, self.d3, self.d4)
    }
}

#[derive(Clone)]
struct V7Input {
    millis: u64,
    bytes: [u8; 10],
}
impl fmt::Debug for V7Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:02x?}", self.millis, self.bytes)
    }
}

#[derive(Clone)]
struct VersionMaxInput {
    bytes: [u8; 16],
}
impl fmt::Debug for VersionMaxInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02x?}", self.bytes)
    }
}

// ---------- Arbitrary ----------

impl<R: Rng> Arbitrary<R> for RoundtripInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        RoundtripInput {
            d1: rng.random(),
            d2: rng.random(),
            d3: rng.random(),
            d4: [
                rng.random(), rng.random(), rng.random(), rng.random(),
                rng.random(), rng.random(), rng.random(), rng.random(),
            ],
        }
    }
}

impl<R: Rng> Arbitrary<R> for V7Input {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let mut bytes = [0u8; 10];
        for b in bytes.iter_mut() { *b = rng.random(); }
        V7Input { millis: rng.random(), bytes }
    }
}

impl<R: Rng> Arbitrary<R> for VersionMaxInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let mut bytes = [0u8; 16];
        for b in bytes.iter_mut() { *b = rng.random(); }
        VersionMaxInput { bytes }
    }
}

// ---------- Mutate (single-point bit-flip on one field) ----------

impl<R: Rng> Mutate<R> for RoundtripInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        // 4 logical slots: d1, d2, d3, one byte in d4
        match rng.random_range(0u8..4) {
            0 => { let b = rng.random_range(0u32..32); out.d1 ^= 1u32 << b; },
            1 => { let b = rng.random_range(0u32..16); out.d2 ^= 1u16 << b; },
            2 => { let b = rng.random_range(0u32..16); out.d3 ^= 1u16 << b; },
            _ => {
                let i = rng.random_range(0..8);
                let b = rng.random_range(0u32..8);
                out.d4[i] ^= 1u8 << b;
            },
        }
        out
    }
}

impl<R: Rng> Mutate<R> for V7Input {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        if rng.random_bool(0.5) {
            let b = rng.random_range(0u32..64);
            out.millis ^= 1u64 << b;
        } else {
            let i = rng.random_range(0..10);
            let b = rng.random_range(0u32..8);
            out.bytes[i] ^= 1u8 << b;
        }
        out
    }
}

impl<R: Rng> Mutate<R> for VersionMaxInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
        let i = rng.random_range(0..16);
        let b = rng.random_range(0u32..8);
        out.bytes[i] ^= 1u8 << b;
        out
    }
}

// ---------- dispatch ----------

fn to_opt(r: PropertyResult) -> Option<bool> {
    match r {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}


fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    if args.len() < 3 {
        eprintln!("Usage: {} <tool> <property> [tests]", args[0]);
        eprintln!("  tool:     crabcheck");
        eprintln!("  property: FromToFieldsLeRoundtrip | V7EncodeByteLayout | VersionMaxRequiresAllOnes");
        return;
    }
    let tool = args[1].as_str();
    let property = args[2].as_str();

    let result = match (tool, property) {
        ("crabcheck", "FromToFieldsLeRoundtrip") => {
            quickcheck(|i: RoundtripInput| {
                to_opt(property_from_to_fields_le_roundtrip(i.d1, i.d2, i.d3, i.d4))
            })
        },
        ("crabcheck", "V7EncodeByteLayout") => {
            quickcheck(|i: V7Input| {
                to_opt(property_v7_encode_byte_layout(i.millis, i.bytes))
            })
        },
        ("crabcheck", "VersionMaxRequiresAllOnes") => {
            quickcheck(|i: VersionMaxInput| {
                to_opt(property_version_max_requires_all_ones(i.bytes))
            })
        },
        _ => panic!("Unknown tool or property: {tool} {property}"),
    };

    println!("Result: {:?}", result);
}
