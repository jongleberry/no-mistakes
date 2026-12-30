use super::{
    analysis_stack_size, on_analysis_stack, rayon_pool_builder, resolve_stack_size,
    run_with_analysis_stack, run_with_analysis_stack_with, ANALYSIS_STACK_SIZE,
};
use rayon::prelude::*;
use std::collections::HashSet;
use std::io;
use std::thread;

#[inline(never)]
fn recurse(remaining: usize, value: u64) -> u64 {
    let buffer = std::hint::black_box([value; 64]);
    if remaining == 0 {
        return buffer[0];
    }
    recurse(remaining - 1, buffer[0].wrapping_add(1))
}

#[test]
fn resolve_stack_size_enforces_minimum_and_respects_larger_rust_min_stack() {
    assert_eq!(ANALYSIS_STACK_SIZE, 32 * 1024 * 1024);
    assert_eq!(resolve_stack_size(None), ANALYSIS_STACK_SIZE);
    assert_eq!(resolve_stack_size(Some("")), ANALYSIS_STACK_SIZE);
    assert_eq!(resolve_stack_size(Some("invalid")), ANALYSIS_STACK_SIZE);
    assert_eq!(resolve_stack_size(Some("1048576")), ANALYSIS_STACK_SIZE);
    assert_eq!(resolve_stack_size(Some("67108864")), 64 * 1024 * 1024);
    assert!(analysis_stack_size() >= ANALYSIS_STACK_SIZE);
}

#[test]
fn run_with_analysis_stack_moves_off_caller_and_reenters_inline() {
    let caller = thread::current().id();
    let (outer, inner, saw_flag, depth_sum) = run_with_analysis_stack(|| {
        let outer = thread::current().id();
        let saw_flag = on_analysis_stack();
        let inner = run_with_analysis_stack(|| {
            assert!(on_analysis_stack());
            thread::current().id()
        })
        .expect("re-entrant call runs inline");
        // 12,000 frames * >512 B each exceeds 6 MiB, verifying the larger stack.
        let depth_sum = recurse(12_000, 0);
        (outer, inner, saw_flag, depth_sum)
    })
    .expect("spawn analysis thread");
    assert_ne!(outer, caller);
    assert_eq!(outer, inner);
    assert!(saw_flag);
    assert_eq!(depth_sum, 12_000);
    assert!(!on_analysis_stack());
}

#[test]
fn run_with_analysis_stack_returns_spawn_error_without_running_work_inline() {
    let mut ran = false;
    let error = run_with_analysis_stack_with(
        || {
            ran = true;
        },
        |_, _| Err(io::Error::new(io::ErrorKind::WouldBlock, "spawn refused")),
    )
    .expect_err("spawn failure must be returned");
    assert_eq!(error.kind(), io::ErrorKind::WouldBlock);
    assert!(error.to_string().contains("spawn refused"), "{error}");
    assert!(!ran, "work must not fall back to the caller stack");
}

#[test]
fn run_with_analysis_stack_propagates_panics() {
    let result = std::panic::catch_unwind(|| {
        run_with_analysis_stack(|| panic!("boom")).expect("thread spawns")
    });
    let payload = result.expect_err("panic should propagate");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"boom"));
}

#[test]
fn rayon_pool_builder_marks_workers_and_honors_thread_count() {
    let pool = rayon_pool_builder(2)
        .thread_name(|index| format!("stack-test-{index}"))
        .build()
        .expect("build pool");
    let worker_ids: HashSet<_> = pool.install(|| {
        (0..16)
            .into_par_iter()
            .map(|_| {
                assert!(on_analysis_stack());
                let worker = thread::current().id();
                let nested =
                    run_with_analysis_stack(|| thread::current().id()).expect("inline reentry");
                assert_eq!(nested, worker);
                assert_eq!(recurse(12_000, 1), 12_001);
                worker
            })
            .collect()
    });
    assert!(!worker_ids.is_empty());
    assert!(worker_ids.len() <= 2);
}
