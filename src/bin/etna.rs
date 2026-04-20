// ETNA workload runner for uuid.
//
// Usage: cargo run --release --bin etna -- <tool> <property>
//   tool:     etna | proptest | quickcheck | crabcheck | hegel
//   property: FromToFieldsLeRoundtrip | V7EncodeByteLayout | VersionMaxRequiresAllOnes | All
//
// Every invocation prints exactly one JSON line to stdout and exits 0
// (except argv parsing, which exits 2).

use crabcheck::quickcheck as crabcheck_qc;
use crabcheck::quickcheck::Arbitrary as CcArbitrary;
use hegel::{generators as hgen, HealthCheck, Hegel, Settings as HegelSettings, TestCase};
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, TestCaseError, TestError};
use quickcheck_etna::{Arbitrary as QcArbitrary, Gen, QuickCheck, ResultStatus, TestResult};
use rand_etna::Rng;
use uuid::etna::{
    property_from_to_fields_le_roundtrip, property_v7_encode_byte_layout,
    property_version_max_requires_all_ones, PropertyResult,
};

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default, Clone, Copy)]
struct Metrics {
    inputs: u64,
    elapsed_us: u128,
}

impl Metrics {
    fn combine(self, other: Metrics) -> Metrics {
        Metrics {
            inputs: self.inputs + other.inputs,
            elapsed_us: self.elapsed_us + other.elapsed_us,
        }
    }
}

type Outcome = (Result<(), String>, Metrics);

fn to_err(r: PropertyResult) -> Result<(), String> {
    match r {
        PropertyResult::Pass | PropertyResult::Discard => Ok(()),
        PropertyResult::Fail(m) => Err(m),
    }
}

const ALL_PROPERTIES: &[&str] = &[
    "FromToFieldsLeRoundtrip",
    "V7EncodeByteLayout",
    "VersionMaxRequiresAllOnes",
];

fn cases_budget() -> u64 {
    std::env::var("ETNA_CASES")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(200)
}

fn run_all<F: FnMut(&str) -> Outcome>(mut f: F) -> Outcome {
    let mut total = Metrics::default();
    for p in ALL_PROPERTIES {
        let (r, m) = f(p);
        total = total.combine(m);
        if let Err(e) = r {
            return (Err(e), total);
        }
    }
    (Ok(()), total)
}

// ============================================================================
// Input wrappers — each property's concrete args bundled into one value so
// quickcheck / crabcheck Arbitrary impls can describe them as a single param.
// ============================================================================

#[derive(Clone)]
struct RoundtripInput {
    d1: u32,
    d2: u16,
    d3: u16,
    d4: [u8; 8],
}

impl fmt::Debug for RoundtripInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:#x} {:#x} {:#x} {:?}",
            self.d1, self.d2, self.d3, self.d4
        )
    }
}

impl fmt::Display for RoundtripInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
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

impl fmt::Display for V7Input {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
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

impl fmt::Display for VersionMaxInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

// ============================================================================
// Canonical witness inputs — used by `tool=etna` to deterministically replay
// the single most-reliable counterexample per property. These must match the
// witness test inputs in tests/etna_witnesses.rs.
// ============================================================================

fn canonical_roundtrip() -> RoundtripInput {
    // d2 low byte (0x11) must differ from d2 high byte (0x22) to expose the
    // byte-swap bug in `to_fields_le`.
    RoundtripInput {
        d1: 0xa1a2a3a4,
        d2: 0x2211,
        d3: 0xc1c2,
        d4: [0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80],
    }
}

fn canonical_v7() -> V7Input {
    // `bytes[0]` and `bytes[1]` differ so the swap in `encode_unix_timestamp_millis`
    // is observable at output bytes[7].
    V7Input {
        millis: 0x0000_0123_4567_89AB,
        bytes: [0xAA, 0xBB, 0x3F, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xCC],
    }
}

fn canonical_version_max() -> VersionMaxInput {
    // Version nibble set to 0xF but not all-ones: triggers the unguarded
    // `0xf => Some(Version::Max)` match arm.
    VersionMaxInput {
        bytes: [
            0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0xF0, 0x08, 0x80, 0x0A, 0x0B, 0x0C, 0x0D, 0x0E,
            0x0F, 0x10,
        ],
    }
}

fn check_from_to_fields_le_roundtrip() -> Result<(), String> {
    let r = canonical_roundtrip();
    to_err(property_from_to_fields_le_roundtrip(r.d1, r.d2, r.d3, r.d4))
}

fn check_v7_encode_byte_layout() -> Result<(), String> {
    let v = canonical_v7();
    to_err(property_v7_encode_byte_layout(v.millis, v.bytes))
}

fn check_version_max_requires_all_ones() -> Result<(), String> {
    let v = canonical_version_max();
    to_err(property_version_max_requires_all_ones(v.bytes))
}

fn run_etna_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_etna_property);
    }
    let t0 = Instant::now();
    let result = match property {
        "FromToFieldsLeRoundtrip" => check_from_to_fields_le_roundtrip(),
        "V7EncodeByteLayout" => check_v7_encode_byte_layout(),
        "VersionMaxRequiresAllOnes" => check_version_max_requires_all_ones(),
        _ => {
            return (
                Err(format!("Unknown property for etna: {property}")),
                Metrics::default(),
            );
        }
    };
    (
        result,
        Metrics {
            inputs: 1,
            elapsed_us: t0.elapsed().as_micros(),
        },
    )
}

// ============================================================================
// quickcheck Arbitrary
// ============================================================================

impl QcArbitrary for RoundtripInput {
    fn arbitrary(g: &mut Gen) -> Self {
        RoundtripInput {
            d1: <u32 as QcArbitrary>::arbitrary(g),
            d2: <u16 as QcArbitrary>::arbitrary(g),
            d3: <u16 as QcArbitrary>::arbitrary(g),
            d4: [
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
                <u8 as QcArbitrary>::arbitrary(g),
            ],
        }
    }
}

impl QcArbitrary for V7Input {
    fn arbitrary(g: &mut Gen) -> Self {
        let mut bytes = [0u8; 10];
        for b in bytes.iter_mut() {
            *b = <u8 as QcArbitrary>::arbitrary(g);
        }
        V7Input {
            millis: <u64 as QcArbitrary>::arbitrary(g),
            bytes,
        }
    }
}

impl QcArbitrary for VersionMaxInput {
    fn arbitrary(g: &mut Gen) -> Self {
        let mut bytes = [0u8; 16];
        for b in bytes.iter_mut() {
            *b = <u8 as QcArbitrary>::arbitrary(g);
        }
        VersionMaxInput { bytes }
    }
}

// ============================================================================
// crabcheck Arbitrary
// ============================================================================

impl<R: Rng> CcArbitrary<R> for RoundtripInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        RoundtripInput {
            d1: rng.random(),
            d2: rng.random(),
            d3: rng.random(),
            d4: [
                rng.random(),
                rng.random(),
                rng.random(),
                rng.random(),
                rng.random(),
                rng.random(),
                rng.random(),
                rng.random(),
            ],
        }
    }
}

impl<R: Rng> CcArbitrary<R> for V7Input {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let mut bytes = [0u8; 10];
        for b in bytes.iter_mut() {
            *b = rng.random();
        }
        V7Input {
            millis: rng.random(),
            bytes,
        }
    }
}

impl<R: Rng> CcArbitrary<R> for VersionMaxInput {
    fn generate(rng: &mut R, _n: usize) -> Self {
        let mut bytes = [0u8; 16];
        for b in bytes.iter_mut() {
            *b = rng.random();
        }
        VersionMaxInput { bytes }
    }
}

// ============================================================================
// proptest strategies
// ============================================================================

fn roundtrip_strategy() -> BoxedStrategy<RoundtripInput> {
    (
        any::<u32>(),
        any::<u16>(),
        any::<u16>(),
        proptest::array::uniform8(any::<u8>()),
    )
        .prop_map(|(d1, d2, d3, d4)| RoundtripInput { d1, d2, d3, d4 })
        .boxed()
}

fn v7_strategy() -> BoxedStrategy<V7Input> {
    (any::<u64>(), proptest::array::uniform10(any::<u8>()))
        .prop_map(|(millis, bytes)| V7Input { millis, bytes })
        .boxed()
}

fn version_max_strategy() -> BoxedStrategy<VersionMaxInput> {
    proptest::array::uniform16(any::<u8>())
        .prop_map(|bytes| VersionMaxInput { bytes })
        .boxed()
}

// ============================================================================
// proptest adapter
// ============================================================================

fn run_proptest_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_proptest_property);
    }
    let counter = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let cfg = proptest::test_runner::Config {
        cases: cases_budget().min(u32::MAX as u64) as u32,
        max_shrink_iters: 32,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    let mut runner = proptest::test_runner::TestRunner::new(cfg);
    let c = counter.clone();
    let result: Result<(), String> = match property {
        "FromToFieldsLeRoundtrip" => runner
            .run(&roundtrip_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_from_to_fields_le_roundtrip(v.d1, v.d2, v.d3, v.d4)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "V7EncodeByteLayout" => runner
            .run(&v7_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_v7_encode_byte_layout(v.millis, v.bytes)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        "VersionMaxRequiresAllOnes" => runner
            .run(&version_max_strategy(), move |v| {
                c.fetch_add(1, Ordering::Relaxed);
                let cex = format!("({:?})", v);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_version_max_requires_all_ones(v.bytes)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => Ok(()),
                    Ok(PropertyResult::Fail(_)) | Err(_) => Err(TestCaseError::fail(cex)),
                }
            })
            .map_err(|e| match e {
                TestError::Fail(reason, _) => reason.to_string(),
                other => other.to_string(),
            }),
        _ => {
            return (
                Err(format!("Unknown property for proptest: {property}")),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = counter.load(Ordering::Relaxed);
    (result, Metrics { inputs, elapsed_us })
}

// ============================================================================
// quickcheck adapter (fork with `etna` feature — fn-pointer API)
// ============================================================================

static QC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn qc_from_to_fields_le_roundtrip(v: RoundtripInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_from_to_fields_le_roundtrip(v.d1, v.d2, v.d3, v.d4) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Discard => TestResult::discard(),
        PropertyResult::Fail(_) => TestResult::failed(),
    }
}

fn qc_v7_encode_byte_layout(v: V7Input) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_v7_encode_byte_layout(v.millis, v.bytes) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Discard => TestResult::discard(),
        PropertyResult::Fail(_) => TestResult::failed(),
    }
}

fn qc_version_max_requires_all_ones(v: VersionMaxInput) -> TestResult {
    QC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_version_max_requires_all_ones(v.bytes) {
        PropertyResult::Pass => TestResult::passed(),
        PropertyResult::Discard => TestResult::discard(),
        PropertyResult::Fail(_) => TestResult::failed(),
    }
}

fn run_quickcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_quickcheck_property);
    }
    QC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let budget = cases_budget();
    let mut qc = QuickCheck::new()
        .tests(budget)
        .max_tests(budget.saturating_mul(4))
        .max_time(Duration::from_secs(86_400));
    let result = match property {
        "FromToFieldsLeRoundtrip" => {
            qc.quicktest(qc_from_to_fields_le_roundtrip as fn(RoundtripInput) -> TestResult)
        }
        "V7EncodeByteLayout" => {
            qc.quicktest(qc_v7_encode_byte_layout as fn(V7Input) -> TestResult)
        }
        "VersionMaxRequiresAllOnes" => qc.quicktest(
            qc_version_max_requires_all_ones as fn(VersionMaxInput) -> TestResult,
        ),
        _ => {
            return (
                Err(format!("Unknown property for quickcheck: {property}")),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = QC_COUNTER.load(Ordering::Relaxed);
    let status = match result.status {
        ResultStatus::Finished => Ok(()),
        ResultStatus::Failed { arguments } => Err(format!("({})", arguments.join(" "))),
        ResultStatus::Aborted { err } => Err(format!("quickcheck aborted: {err:?}")),
        ResultStatus::TimedOut => Err("quickcheck timed out".to_string()),
        ResultStatus::GaveUp => Err(format!(
            "quickcheck gave up after {} tests",
            result.n_tests_passed
        )),
    };
    (status, Metrics { inputs, elapsed_us })
}

// ============================================================================
// crabcheck adapter (fn-pointer API)
// ============================================================================

static CC_COUNTER: AtomicU64 = AtomicU64::new(0);

fn cc_from_to_fields_le_roundtrip(v: RoundtripInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_from_to_fields_le_roundtrip(v.d1, v.d2, v.d3, v.d4) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_v7_encode_byte_layout(v: V7Input) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_v7_encode_byte_layout(v.millis, v.bytes) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn cc_version_max_requires_all_ones(v: VersionMaxInput) -> Option<bool> {
    CC_COUNTER.fetch_add(1, Ordering::Relaxed);
    match property_version_max_requires_all_ones(v.bytes) {
        PropertyResult::Pass => Some(true),
        PropertyResult::Fail(_) => Some(false),
        PropertyResult::Discard => None,
    }
}

fn run_crabcheck_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_crabcheck_property);
    }
    CC_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let cc_config = crabcheck_qc::Config {
        tests: cases_budget(),
    };
    let result = match property {
        "FromToFieldsLeRoundtrip" => {
            crabcheck_qc::quickcheck_with_config(cc_config, cc_from_to_fields_le_roundtrip)
        }
        "V7EncodeByteLayout" => {
            crabcheck_qc::quickcheck_with_config(cc_config, cc_v7_encode_byte_layout)
        }
        "VersionMaxRequiresAllOnes" => {
            crabcheck_qc::quickcheck_with_config(cc_config, cc_version_max_requires_all_ones)
        }
        _ => {
            return (
                Err(format!("Unknown property for crabcheck: {property}")),
                Metrics::default(),
            );
        }
    };
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = CC_COUNTER.load(Ordering::Relaxed);
    let status = match result.status {
        crabcheck_qc::ResultStatus::Finished => Ok(()),
        crabcheck_qc::ResultStatus::Failed { arguments } => {
            Err(format!("({})", arguments.join(" ")))
        }
        crabcheck_qc::ResultStatus::TimedOut => Err("crabcheck timed out".to_string()),
        crabcheck_qc::ResultStatus::GaveUp => Err(format!(
            "crabcheck gave up: passed={}, discarded={}",
            result.passed, result.discarded
        )),
        crabcheck_qc::ResultStatus::Aborted { error } => {
            Err(format!("crabcheck aborted: {error}"))
        }
    };
    (status, Metrics { inputs, elapsed_us })
}

// ============================================================================
// hegel adapter (real hegeltest 0.3.7 — panic-on-cex API)
// ============================================================================

static HG_COUNTER: AtomicU64 = AtomicU64::new(0);

fn hegel_settings() -> HegelSettings {
    HegelSettings::new()
        .test_cases(cases_budget())
        .suppress_health_check(HealthCheck::all())
}

fn hg_draw_u8(tc: &TestCase) -> u8 {
    let v = tc.draw(hgen::integers::<u32>().min_value(0).max_value(255));
    v as u8
}

fn hg_draw_u16(tc: &TestCase) -> u16 {
    let v = tc.draw(hgen::integers::<u32>().min_value(0).max_value(65535));
    v as u16
}

fn hg_draw_u32(tc: &TestCase) -> u32 {
    let hi = tc.draw(hgen::integers::<u32>().min_value(0).max_value(65535));
    let lo = tc.draw(hgen::integers::<u32>().min_value(0).max_value(65535));
    (hi << 16) | lo
}

fn hg_draw_u64(tc: &TestCase) -> u64 {
    let hi = hg_draw_u32(tc) as u64;
    let lo = hg_draw_u32(tc) as u64;
    (hi << 32) | lo
}

fn run_hegel_property(property: &str) -> Outcome {
    if property == "All" {
        return run_all(run_hegel_property);
    }
    HG_COUNTER.store(0, Ordering::Relaxed);
    let t0 = Instant::now();
    let settings = hegel_settings();
    let run_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match property {
        "FromToFieldsLeRoundtrip" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let d1 = hg_draw_u32(&tc);
                let d2 = hg_draw_u16(&tc);
                let d3 = hg_draw_u16(&tc);
                let mut d4 = [0u8; 8];
                for b in d4.iter_mut() {
                    *b = hg_draw_u8(&tc);
                }
                let cex = format!("({:#x} {:#x} {:#x} {:?})", d1, d2, d3, d4);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_from_to_fields_le_roundtrip(d1, d2, d3, d4)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "V7EncodeByteLayout" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let millis = hg_draw_u64(&tc);
                let mut bytes = [0u8; 10];
                for b in bytes.iter_mut() {
                    *b = hg_draw_u8(&tc);
                }
                let cex = format!("({} {:02x?})", millis, bytes);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_v7_encode_byte_layout(millis, bytes)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        "VersionMaxRequiresAllOnes" => {
            Hegel::new(|tc: TestCase| {
                HG_COUNTER.fetch_add(1, Ordering::Relaxed);
                let mut bytes = [0u8; 16];
                for b in bytes.iter_mut() {
                    *b = hg_draw_u8(&tc);
                }
                let cex = format!("({:02x?})", bytes);
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    property_version_max_requires_all_ones(bytes)
                }));
                match out {
                    Ok(PropertyResult::Pass) | Ok(PropertyResult::Discard) => {}
                    Ok(PropertyResult::Fail(_)) | Err(_) => panic!("{}", cex),
                }
            })
            .settings(settings.clone())
            .run();
        }
        _ => panic!("__unknown_property:{}", property),
    }));
    let elapsed_us = t0.elapsed().as_micros();
    let inputs = HG_COUNTER.load(Ordering::Relaxed);
    let metrics = Metrics { inputs, elapsed_us };
    let status = match run_result {
        Ok(()) => Ok(()),
        Err(e) => {
            let msg = if let Some(s) = e.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = e.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "hegel panicked with non-string payload".to_string()
            };
            if let Some(rest) = msg.strip_prefix("__unknown_property:") {
                return (
                    Err(format!("Unknown property for hegel: {rest}")),
                    Metrics::default(),
                );
            }
            Err(msg
                .strip_prefix("Property test failed: ")
                .unwrap_or(&msg)
                .to_string())
        }
    };
    (status, metrics)
}

// ============================================================================
// dispatch + main
// ============================================================================

fn run(tool: &str, property: &str) -> Outcome {
    match tool {
        "etna" => run_etna_property(property),
        "proptest" => run_proptest_property(property),
        "quickcheck" => run_quickcheck_property(property),
        "crabcheck" => run_crabcheck_property(property),
        "hegel" => run_hegel_property(property),
        _ => (Err(format!("Unknown tool: {tool}")), Metrics::default()),
    }
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn emit_json(
    tool: &str,
    property: &str,
    status: &str,
    metrics: Metrics,
    counterexample: Option<&str>,
    error: Option<&str>,
) {
    let cex = counterexample.map_or("null".to_string(), json_str);
    let err = error.map_or("null".to_string(), json_str);
    println!(
        "{{\"status\":{},\"tests\":{},\"discards\":0,\"time\":{},\"counterexample\":{},\"error\":{},\"tool\":{},\"property\":{}}}",
        json_str(status),
        metrics.inputs,
        json_str(&format!("{}us", metrics.elapsed_us)),
        cex,
        err,
        json_str(tool),
        json_str(property),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: {} <tool> <property>", args[0]);
        eprintln!("Tools: etna | proptest | quickcheck | crabcheck | hegel");
        eprintln!(
            "Properties: FromToFieldsLeRoundtrip | V7EncodeByteLayout | VersionMaxRequiresAllOnes | All"
        );
        std::process::exit(2);
    }
    let (tool, property) = (args[1].as_str(), args[2].as_str());

    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(tool, property)));
    std::panic::set_hook(previous_hook);

    let (result, metrics) = match caught {
        Ok(outcome) => outcome,
        Err(payload) => {
            let msg = if let Some(s) = payload.downcast_ref::<String>() {
                s.clone()
            } else if let Some(s) = payload.downcast_ref::<&str>() {
                s.to_string()
            } else {
                "panic with non-string payload".to_string()
            };
            emit_json(tool, property, "aborted", Metrics::default(), None, Some(&msg));
            return;
        }
    };

    match result {
        Ok(()) => emit_json(tool, property, "passed", metrics, None, None),
        Err(e) => emit_json(tool, property, "failed", metrics, Some(&e), None),
    }
}
