// SPDX-FileCopyrightText: 2026 Marcus Baw and Baw Medical Ltd
// SPDX-License-Identifier: AGPL-3.0-or-later

//! Deterministic Rust allocation budgets for warmed FHIR operations through
//! JSON encoding. The allocator is local to this integration-test executable.
#![cfg(all(feature = "cli", feature = "serve"))]

use sct_rs::commands::serve::{ops, pool::ConnectionPool};
use sct_rs::commands::{ndjson, sqlite};
use serde_json::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::path::Path;

#[global_allocator]
static ALLOCATOR: CountingSystem = CountingSystem;
struct CountingSystem;

thread_local! {
    static USAGE: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}

// No allocation, locking or unwinding inside the allocator. Count the full
// new size of reallocations, not the change in live bytes.
fn charge(size: usize) {
    let _ = USAGE.try_with(|usage| {
        if let Some((calls, bytes)) = usage.get() {
            usage.set(Some((calls.saturating_add(1), bytes.saturating_add(size))));
        }
    });
}

// SAFETY: every request is forwarded to System with its original pointer,
// size and layout. The counters never inspect or modify the allocation.
unsafe impl GlobalAlloc for CountingSystem {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        charge(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        charge(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        charge(size);
        unsafe { System.realloc(ptr, layout, size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn check(name: &str, max_calls: usize, max_bytes: usize, mut op: impl FnMut() -> Value) -> Value {
    let expected = op();
    let encoded = serde_json::to_vec(&expected).unwrap();
    for _ in 0..3 {
        USAGE.set(Some((0, 0)));
        let actual = serde_json::to_vec(&op()).unwrap();
        let (calls, bytes) = USAGE.take().unwrap();
        assert_eq!(actual, encoded);
        eprintln!("{name}: {calls} allocations, {bytes} bytes");
        assert!(
            calls > 0 && calls <= max_calls && bytes <= max_bytes,
            "{name}: {calls}/{max_calls} allocations, {bytes}/{max_bytes} requested bytes"
        );
    }
    expected
}

#[test]
fn warm_fhir_operations_stay_within_allocation_budgets() {
    let dir = tempfile::tempdir().unwrap();
    let ndjson = dir.path().join("fixture.ndjson");
    let db = dir.path().join("fixture.db");
    ndjson::run(ndjson::Args {
        rf2_dirs: vec![Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/rf2/SnomedCT_SyntheticTest_PRODUCTION_20260101T120000Z")],
        locale: "en-GB".into(),
        output: Some(ndjson.clone()),
        include_inactive: false,
        refsets: ndjson::RefsetMode::Simple,
    })
    .unwrap();
    sqlite::run(sqlite::Args {
        input: ndjson,
        output: Some(db.clone()),
        transitive_closure: true,
        include_self: false,
    })
    .unwrap();
    let pool = ConnectionPool::open(&db, 1, 8192).unwrap();
    pool.with(|conn| {
        let version = ops::release_version(conn);
        // Roughly 20% headroom above warm counts. Re-measure both calls
        // and requested bytes before raising either limit.
        let lookup = check("lookup", 92, 13_100, || {
            ops::lookup_with_version(conn, "22298006", &[], version.as_deref()).unwrap()
        });
        assert_eq!(
            lookup["parameter"][1]["valueString"],
            "Myocardial infarction"
        );
        let valid = check("validate", 22, 3_100, || {
            ops::validate_code(conn, "22298006", None).unwrap()
        });
        assert_eq!(valid["parameter"][0]["valueBoolean"], true);
        let relationship = check("subsumes", 15, 2_500, || {
            ops::subsumes_with_tct(conn, "46635009", "73211009", true).unwrap()
        });
        assert_eq!(relationship["parameter"][0]["valueCode"], "subsumed-by");
        let member = check("membership", 180, 23_500, || {
            ops::validate_code_in_ecl(conn, "<<73211009", "46635009", None, None).unwrap()
        });
        assert_eq!(member["parameter"][0]["valueBoolean"], true);
    });
}
