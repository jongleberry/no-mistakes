use super::{
    global_pool_size, init_rayon_threads, init_rayon_threads_with_builder,
    install_global_pool_with, InstallError, JobsArg,
};
use std::io;
use std::process::Command;

fn recorded_rayon_threads() -> Option<usize> {
    super::RECORDED_RAYON_THREADS.get().copied()
}

fn failing_build(count: usize, message: &'static str) -> Result<(), rayon::ThreadPoolBuildError> {
    no_mistakes_invocation::stack::rayon_pool_builder(count)
        .spawn_handler(move |_| Err(io::Error::new(io::ErrorKind::WouldBlock, message)))
        .build_global()
}

#[test]
fn install_global_pool_queries_existing_pool_and_returns_spawn_errors() {
    let global = rayon::current_num_threads();
    let requested = global + 1;
    assert_eq!(
        install_global_pool_with(requested, |_| Ok(()), || unreachable!()).ok(),
        Some(requested)
    );
    let already_initialized = || {
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build_global();
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build_global()
    };
    assert_eq!(
        install_global_pool_with(
            requested,
            |_| already_initialized(),
            || global_pool_size(rayon::current_num_threads)
        )
        .ok(),
        Some(global)
    );
    let local = rayon::ThreadPoolBuilder::new()
        .num_threads(requested)
        .build()
        .unwrap();
    local.install(|| {
        assert_eq!(rayon::current_num_threads(), requested);
        assert_eq!(
            install_global_pool_with(
                requested,
                |_| already_initialized(),
                || global_pool_size(rayon::current_num_threads)
            )
            .ok(),
            Some(global)
        );
    });
    let spawn_failure = no_mistakes_invocation::stack::rayon_pool_builder(requested)
        .spawn_handler(|_| Err(io::Error::new(io::ErrorKind::WouldBlock, "spawn refused")))
        .build()
        .unwrap_err();
    let error = install_global_pool_with(
        requested,
        |_| Err(spawn_failure),
        || panic!("spawn failure must not query existing global pool"),
    );
    let Some(InstallError::Build(message)) = error.err() else {
        panic!("expected build error");
    };
    assert!(
        message.contains("failed to initialize analysis worker pool"),
        "{message}"
    );
    assert!(message.contains("spawn refused"), "{message}");
}

#[test]
fn failed_global_pool_query_does_not_record_a_fictional_size() {
    let recorded = std::sync::OnceLock::<usize>::new();
    let error = global_pool_size(|| panic!("global initialization failed"))
        .expect_err("panicking size query must return an error");
    let message = error.to_string();
    assert!(
        message.contains("failed to query global Rayon pool size"),
        "{message}"
    );
    assert!(
        message.contains("global initialization failed"),
        "{message}"
    );
    assert!(recorded.get().is_none());

    let owned = global_pool_size(|| panic!("{}", "owned panic"))
        .expect_err("formatted panic payload must return an error");
    assert!(owned.to_string().contains("owned panic"), "{owned}");

    let non_string = global_pool_size(|| std::panic::panic_any(42usize))
        .expect_err("non-string panic payload must return an error");
    assert!(
        non_string.to_string().contains("thread panicked"),
        "{non_string}"
    );
    assert_eq!(global_pool_size(|| 3).unwrap(), 3);
}

#[test]
fn failed_build_global_remembers_error_on_later_init_in_fresh_process() {
    const CHILD_ENV: &str = "NM_FAILED_RAYON_INIT_CHILD";
    const TEST: &str =
        "cli::rayon_pool::failure_tests::failed_build_global_remembers_error_on_later_init_in_fresh_process";
    if std::env::var_os(CHILD_ENV).is_some() {
        let first = init_rayon_threads_with_builder(JobsArg { jobs: 2 }, |count| {
            failing_build(count, "spawn refused")
        })
        .expect_err("first failed build_global must return an error")
        .to_string();
        assert!(
            first.contains("failed to initialize analysis worker pool"),
            "{first}"
        );
        assert!(first.contains("spawn refused"), "{first}");
        assert!(recorded_rayon_threads().is_none());

        for jobs in [2, 4] {
            let repeated = init_rayon_threads(JobsArg { jobs })
                .expect_err("later init after failed build_global must return cached error")
                .to_string();
            assert_eq!(repeated, first);
            assert!(recorded_rayon_threads().is_none());
        }

        let query_error = global_pool_size(rayon::current_num_threads)
            .expect_err("querying uninitialized global pool must return an error")
            .to_string();
        assert!(
            query_error.contains("failed to query global Rayon pool size"),
            "{query_error}"
        );
        assert_eq!(
            no_mistakes_postgres_sql::source::install_source_batch(2, rayon::current_num_threads)
                .unwrap(),
            2
        );
        return;
    }

    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", TEST])
        .env(CHILD_ENV, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert!(
        child.status.success() && stdout.contains("1 passed"),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
}

#[test]
fn external_failed_build_global_returns_query_error_without_recording() {
    const CHILD_ENV: &str = "NM_FAILED_RAYON_EXTERNAL_CHILD";
    const TEST: &str =
        "cli::rayon_pool::failure_tests::external_failed_build_global_returns_query_error_without_recording";
    if std::env::var_os(CHILD_ENV).is_some() {
        let _ = failing_build(2, "external spawn refused");
        for _ in 0..2 {
            let error = init_rayon_threads(JobsArg { jobs: 2 })
                .expect_err("poisoned global pool must return query error")
                .to_string();
            assert!(
                error.contains("failed to query global Rayon pool size"),
                "{error}"
            );
            assert!(recorded_rayon_threads().is_none());
        }
        return;
    }

    let child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", TEST])
        .env(CHILD_ENV, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&child.stdout);
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert!(
        child.status.success() && stdout.contains("1 passed"),
        "stdout:\n{stdout}\nstderr:\n{stderr}"
    );
}
