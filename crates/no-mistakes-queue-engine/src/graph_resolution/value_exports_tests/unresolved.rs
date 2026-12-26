use super::{resolve_case, resolved, unresolved, with_export_from, with_exported};
use crate::extract_model::FileFacts;
use std::collections::HashMap;
use std::path::PathBuf;

#[test]
fn unresolved_missing_ambiguous_and_cyclic_reexports_keep_seen_exports() {
    let ambig = FileFacts {
        star_exports: vec!["./a".into(), "./b".into()],
        ..Default::default()
    };
    let mut local_reexport = FileFacts::default();
    local_reexport.reexports.extend([
        ("sweep".into(), "sweep".into()),
        ("cleanup".into(), "sweep".into()),
    ]);
    let mut local_exported = with_exported("sweep");
    local_exported
        .reexports
        .push(("cleanup".into(), "sweep".into()));

    let facts = HashMap::from([
        (
            PathBuf::from("/missing.ts"),
            with_export_from(&[("cleanup", "./absent", "sweep")]),
        ),
        (PathBuf::from("/a.ts"), with_exported("sweep")),
        (PathBuf::from("/b.ts"), with_exported("sweep")),
        (PathBuf::from("/ambig.ts"), ambig),
        (
            PathBuf::from("/cycle.ts"),
            with_export_from(&[
                ("cleanup", "./cycle", "sweep"),
                ("sweep", "./cycle", "cleanup"),
            ]),
        ),
        (PathBuf::from("/local-reexport.ts"), local_reexport),
        (PathBuf::from("/local-exported.ts"), local_exported),
    ]);
    let edges = [
        ("/ambig.ts", "./a", "/a.ts"),
        ("/ambig.ts", "./b", "/b.ts"),
        ("/cycle.ts", "./cycle", "/cycle.ts"),
    ];
    assert_eq!(
        resolve_case(&facts, &edges, "/missing.ts", "cleanup"),
        unresolved(&["cleanup", "sweep"])
    );
    assert_eq!(
        resolve_case(&facts, &edges, "/ambig.ts", "sweep"),
        unresolved(&["sweep"])
    );
    assert_eq!(
        resolve_case(&facts, &edges, "/cycle.ts", "cleanup"),
        unresolved(&["cleanup", "sweep"])
    );
    assert_eq!(
        resolve_case(&facts, &edges, "/local-reexport.ts", "cleanup"),
        resolved("/local-reexport.ts", "sweep")
    );
    assert_eq!(
        resolve_case(&facts, &edges, "/local-exported.ts", "cleanup"),
        resolved("/local-exported.ts", "sweep")
    );
}
