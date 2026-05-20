//! Fault-localization integration tests for uuid.

#![cfg(feature = "v7")]

use std::fmt;

use crabcheck::quickcheck::{Arbitrary, Mutate};
use rand_etna::Rng;
use uuid::etna::{
    property_from_to_fields_le_roundtrip, property_v7_encode_byte_layout,
    property_version_max_requires_all_ones, PropertyResult,
};

#[derive(Clone)]
struct RoundtripInput { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }
impl fmt::Debug for RoundtripInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:#x} {:#x} {:#x} {:?}", self.d1, self.d2, self.d3, self.d4)
    }
}

#[derive(Clone)]
struct V7Input { millis: u64, bytes: [u8; 10] }
impl fmt::Debug for V7Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:02x?}", self.millis, self.bytes)
    }
}

#[derive(Clone)]
struct VersionMaxInput { bytes: [u8; 16] }
impl fmt::Debug for VersionMaxInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "{:02x?}", self.bytes) }
}

impl<R: Rng> Arbitrary<R> for RoundtripInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        RoundtripInput {
            d1: rng.random(), d2: rng.random(), d3: rng.random(),
            d4: [rng.random(), rng.random(), rng.random(), rng.random(),
                 rng.random(), rng.random(), rng.random(), rng.random()],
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

impl<R: Rng> Mutate<R> for RoundtripInput {
    fn mutate(&self, rng: &mut R, _n: usize) -> Self {
        let mut out = self.clone();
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

fn to_opt(r: PropertyResult) -> Option<bool> {
    match r {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn property_from_to_fields_le_roundtrip_test(i: RoundtripInput) -> Option<bool> {
    to_opt(property_from_to_fields_le_roundtrip(i.d1, i.d2, i.d3, i.d4))
}
fn property_v7_encode_byte_layout_test(i: V7Input) -> Option<bool> {
    to_opt(property_v7_encode_byte_layout(i.millis, i.bytes))
}
fn property_version_max_requires_all_ones_test(i: VersionMaxInput) -> Option<bool> {
    to_opt(property_version_max_requires_all_ones(i.bytes))
}

fn emit_locate_json(r: &crabcheck::profiling::LocateResult) {
    use crabcheck::quickcheck::ResultStatus;
    let status = match &r.run.status {
        ResultStatus::Failed { .. } => "Failed",
        ResultStatus::Finished => "Finished",
        ResultStatus::GaveUp => "GaveUp",
        ResultStatus::TimedOut => "TimedOut",
        ResultStatus::Aborted { .. } => "Aborted",
    };
    let top = if let Some(s) = r.top() {
        serde_json::json!({
            "rank": s.rank, "file": s.region.file, "function": s.region.function,
            "start_line": s.region.start_line, "end_line": s.region.end_line,
            "ochiai": s.region.suspiciousness.ochiai, "delta": s.region.delta,
            "panic_overlap": s.panic_overlap,
            "confidence": format!("{}", s.confidence),
            "confidence_rule": s.confidence_rule,
        })
    } else { serde_json::Value::Null };
    let top_5: Vec<_> = r.suspects.iter().take(5).map(|s| serde_json::json!({
        "rank": s.rank, "file": s.region.file, "function": s.region.function,
        "start_line": s.region.start_line, "end_line": s.region.end_line,
        "confidence": format!("{}", s.confidence),
        "confidence_rule": s.confidence_rule,
        "panic_overlap": s.panic_overlap,
    })).collect();
    let diags: Vec<_> = r.diagnostics.iter().map(|d| d.tag()).collect();
    let out = serde_json::json!({
        "status": status, "passed": r.run.passed, "discarded": r.run.discarded,
        "n_panics": r.n_panics, "n_suspects": r.suspects.len(),
        "top": top, "top_5": top_5, "diagnostics": diags,
    });
    println!("@@LOCATE@@ {}", out);
}

#[test]
fn locate_from_to_fields_le_roundtrip() {
    let report = crabcheck::quickcheck_with_locate!(property_from_to_fields_le_roundtrip_test, "uuid");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_v7_encode_byte_layout() {
    let report = crabcheck::quickcheck_with_locate!(property_v7_encode_byte_layout_test, "uuid");
    eprintln!("{report}");
    emit_locate_json(&report);
}

#[test]
fn locate_version_max_requires_all_ones() {
    let report = crabcheck::quickcheck_with_locate!(property_version_max_requires_all_ones_test, "uuid");
    eprintln!("{report}");
    emit_locate_json(&report);
}
