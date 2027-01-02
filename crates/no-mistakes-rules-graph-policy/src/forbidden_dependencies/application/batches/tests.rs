use super::*;
use crate::forbidden_dependencies::check;
use no_mistakes_core::diagnostics::{current_timing_kind, InvocationObserver};
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

fn pool(workers: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap()
}

#[test]
fn parallel_roots_keep_the_serial_findings_and_exception_usage() {
    crate::tests::ensure_installed();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/forbidden-dependencies-globs/fixture");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let run = |workers| {
        let observer = InvocationObserver::new(true);
        let findings = pool(workers).install(|| {
            with_observer(Some(observer.clone()), || {
                check(&root, &config, None).unwrap()
            })
        });
        let work = observer.snapshot().work;
        (
            findings,
            work.get("forbidden_dependencies.parallel_roots")
                .copied()
                .unwrap_or_default(),
        )
    };
    let (serial, count) = run(1);
    assert_eq!(count, 0);
    assert_eq!(serial.len(), 9);
    let (parallel, count) = run(4);
    assert!(count > 1);
    assert_eq!(parallel, serial);
}

#[test]
fn stolen_walks_share_the_observer_and_merge_in_root_order() {
    let pool = pool(2);
    let observer = InvocationObserver::new(true);
    let (tx, rx) = mpsc::channel();
    let rx = Mutex::new(rx);
    let roots = [(PathBuf::from("a.ts"), "a"), (PathBuf::from("b.ts"), "b")];
    let result = pool.install(|| {
        with_observer(Some(observer.clone()), || {
            collect(&roots, &Gaps::default(), |batch| {
                assert_eq!(batch.len(), 1);
                assert!(Arc::ptr_eq(&current().unwrap(), &observer));
                assert_eq!(current_timing_kind(), TimingKind::Parallel);
                let (path, label) = &batch[0];
                if *label == "a" {
                    let other = rx
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(10))
                        .unwrap();
                    assert_ne!(other, std::thread::current().id());
                } else {
                    tx.send(std::thread::current().id()).unwrap();
                }
                let mut out = Output::default();
                out.reached_files.insert(path.clone());
                out.findings.push(RuleFinding {
                    rule: "forbidden-dependencies".into(),
                    file: path.display().to_string(),
                    line: 1,
                    message: label.to_string(),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    import: None,
                    target: None,
                });
                out
            })
        })
    });
    assert_eq!(result.reached_files.len(), 2);
    assert_eq!(
        result
            .findings
            .iter()
            .map(|f| f.file.as_str())
            .collect::<Vec<_>>(),
        ["a.ts", "b.ts"]
    );
    assert!(pool
        .broadcast(|_| current().is_none())
        .iter()
        .all(|clean| *clean));
}

#[test]
fn one_root_or_an_undecided_name_keeps_the_whole_walk_together() {
    let roots = [(PathBuf::from("a.rs"), "a"), (PathBuf::from("b.rs"), "b")];
    let mut gaps = Gaps::default();
    gaps.insert(Path::new("a.rs"), Vec::new());
    pool(2).install(|| {
        for (slice, links) in [(&roots[..1], &Gaps::default()), (&roots[..], &gaps)] {
            collect(slice, links, |batch| {
                assert_eq!(batch, slice);
                Output::default()
            });
        }
    });
}
