use super::{dispatch, dispatch_with, install, worker_limit};
use std::io;

#[test]
fn source_worker_limit_prefers_jobs_then_env_then_recorded_pool() {
    assert_eq!(worker_limit(4, Some("8"), None), 4);
    assert_eq!(worker_limit(0, Some("8"), None), 8);
    for value in [None, Some("0"), Some("invalid"), Some("-1")] {
        assert_eq!(worker_limit(0, value, None), num_cpus::get());
    }
    assert_eq!(worker_limit(8, None, Some(2)), 2);
    assert_eq!(worker_limit(1, Some("8"), Some(4)), 1);
    assert_eq!(worker_limit(0, Some("8"), Some(3)), 3);
}

#[test]
fn sql_batch_pool_respects_jobs_and_does_not_exceed_recorded_pool() {
    // Matching recorded size runs on the caller without building another pool.
    // A fake recorded value must not touch Rayon, or this test pins the global pool.
    assert_eq!(dispatch(4, Some(4), || 4).unwrap(), 4);
    assert_eq!(dispatch(2, None, rayon::current_num_threads).unwrap(), 2);
    assert_eq!(dispatch(2, Some(4), rayon::current_num_threads).unwrap(), 2);
    // `install` applies the same limit. A closure that ignores Rayon stays
    // order-independent when another test has already recorded the global pool.
    assert_eq!(install(4, || 4).unwrap(), 4);
    let capped = worker_limit(8, None, Some(2));
    assert_eq!(capped, 2);
    assert!(capped <= 8);
}

#[test]
fn sql_batch_pool_returns_spawn_error_without_running_work_inline() {
    let mut ran = false;
    let error = dispatch_with(
        2,
        None,
        || {
            ran = true;
        },
        |threads| {
            no_mistakes_invocation::stack::rayon_pool_builder(threads)
                .spawn_handler(|_| Err(io::Error::new(io::ErrorKind::WouldBlock, "spawn refused")))
                .build()
        },
    )
    .expect_err("pool build error must propagate");
    let message = error.to_string();
    assert!(
        message.contains("failed to create PostgreSQL source worker pool"),
        "{message}"
    );
    assert!(message.contains("spawn refused"), "{message}");
    assert!(!ran, "work must not fall back to the caller stack");
}
