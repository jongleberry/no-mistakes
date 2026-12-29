use super::super::owners;
use super::{direct_edges, paths, EdgeKind, PathInterner};
use crate::codebase::ts_source::VisiblePathSnapshot;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};
use std::time::Duration;

#[test]
fn direct_links_overlap_and_keep_file_order_and_multiplicity() {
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
    let edges = pool.install(|| {
        direct_edges(
            &files,
            || {
                // Both jobs must start before either can resolve its first path.
                let mut count = entered.lock().unwrap();
                *count += 1;
                ready.notify_all();
                let (count, _) = ready
                    .wait_timeout_while(count, Duration::from_secs(5), |n| *n < 2)
                    .unwrap();
                assert_eq!(*count, 2);
                |_, _| Some(target.as_path())
            },
            &PathInterner::new(),
        )
    });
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
