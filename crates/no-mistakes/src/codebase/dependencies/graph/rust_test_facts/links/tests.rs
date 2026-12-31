use super::super::owners;
use super::{direct_edges, paths, plan, EdgeKind, NodeId, PathInterner, RustTestFacts};
use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[test]
fn direct_links_overlap_and_keep_file_order_and_multiplicity() {
    check_links(false);
}

#[test]
fn plan_links_overlap_once_per_file_and_keep_reverse_links_and_edge_order() {
    check_links(true);
}

fn check_links(plan_mode: bool) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rust-workspace-aliases")
        .canonicalize()
        .unwrap();
    let sources = VisiblePathSnapshot::new(&root).source_store_for(&root);
    let app = root.join("crates/app/src");
    let inputs = [app.join("consumer.rs"), app.join("counterexamples.rs")];
    let files = inputs.each_ref().map(|file| {
        let parsed = owners::parse(file, &sources).unwrap();
        assert!(paths(&parsed).count() > 1);
        (file, app.as_path(), Some(parsed))
    });
    let target = app.join("lib.rs");
    let entered = Mutex::new(0);
    let ready = Condvar::new();
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .unwrap();
    let wait_for_both = || {
        let mut count = entered.lock().unwrap();
        *count += 1;
        ready.notify_all();
        let (count, _) = ready
            .wait_timeout_while(count, Duration::from_secs(5), |n| *n < 2)
            .unwrap();
        assert_eq!(*count, 2);
    };
    let interner = PathInterner::new();
    let edges = pool.install(|| {
        if plan_mode {
            let mut facts = RustTestFacts::default();
            let mut edges = Vec::new();
            plan::extend(
                &files,
                || {
                    |file, parsed| {
                        wait_for_both();
                        let from = NodeId::file_in(&interner, file);
                        let to = NodeId::file_in(&interner, &target);
                        let edges = paths(parsed)
                            .map(|_| (from.clone(), to.clone(), EdgeKind::RustUse))
                            .collect();
                        (edges, vec![target.as_path()])
                    }
                },
                &mut facts,
                &mut edges,
            );
            assert_eq!(facts.added_links.len(), 1);
            let users = &facts.added_links[&target];
            assert_eq!(users.len(), inputs.len());
            assert!(inputs.iter().all(|file| users.contains(file)));
            edges
        } else {
            direct_edges(
                &files,
                || {
                    wait_for_both();
                    |_, _| Some(target.as_path())
                },
                &interner,
            )
        }
    });
    assert_eq!(*entered.lock().unwrap(), inputs.len());
    let expected = files
        .iter()
        .flat_map(|(file, _, parsed)| paths(parsed.as_ref().unwrap()).map(move |_| file.as_path()));
    let actual = edges.iter().map(|(from, to, kind)| {
        assert_eq!(to.as_file(), Some(target.as_path()));
        assert_eq!(*kind, EdgeKind::RustUse);
        from.as_file().unwrap()
    });
    assert!(actual.eq(expected));
}

#[test]
fn chained_globs_keep_the_same_conditional_links_across_worker_counts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-workspace-plan/globs-beside-module")
        .canonicalize()
        .unwrap();
    let run = |jobs| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(jobs)
            .build()
            .unwrap();
        pool.install(|| {
            let snapshot = VisiblePathSnapshot::new(&root);
            let files = snapshot.paths_for(&root);
            let sources = snapshot.source_store_for(&root);
            let interner = PathInterner::new();
            let (facts, mut edges) =
                super::super::collect(&root, &files, &sources, &interner, true, true, None);
            // The second glob goes through a module supplied by the first one.
            assert!(facts.added_link(
                &root.join("engine/src/posix/hub/timers.rs"),
                &root.join("app/tests/timers.rs"),
            ));
            edges.retain(|(_, _, kind)| matches!(kind, EdgeKind::RustUse | EdgeKind::RustReexport));
            (facts.added_links, edges)
        })
    };
    assert_eq!(run(1), run(2));
}
