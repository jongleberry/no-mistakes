use super::*;

#[test]
fn swift_visibility_mixed_xcode_sources_keep_import_and_reference_edges() {
    let interner = PathInterner::new();
    let (root, facts, builders) = xcode_edges(
        &interner,
        "swift-xcode-mixed-members",
        &[
            "Library/CoreSources/Engine.swift",
            "Library/Synced/Model.swift",
        ],
    );
    let source = RepoPath::resolve_os_path(&root, "Client/AppSources/App.swift");
    let explicit = RepoPath::resolve_os_path(&root, "Library/CoreSources/Engine.swift");
    let synced = RepoPath::resolve_os_path(&root, "Library/Synced/Model.swift");
    let library = facts
        .packages
        .iter()
        .find_map(|p| p.targets.get("CoreLib"))
        .unwrap();
    assert!(library.members.contains(&explicit));
    assert!(library.members.contains(&synced));
    assert!(library.roots.iter().any(|r| synced.starts_with(r)));
    assert!(!library.roots.iter().any(|r| explicit.starts_with(r)));

    for (builder, edges) in builders {
        for (file, kind) in [
            (&synced, EdgeKind::SwiftImport),
            (&explicit, EdgeKind::SwiftImport),
            (&explicit, EdgeKind::SwiftReference),
        ] {
            let edge = (
                NodeId::file_in(&interner, &source),
                NodeId::file_in(&interner, file),
                kind,
            );
            assert!(edges.contains(&edge), "{builder} {kind:?} to {file:?}");
        }
    }
}

#[test]
fn swift_visibility_external_xcode_sources_reach_both_test_targets() {
    assert_external_sources(
        "swift-xcode-external-sources",
        &[("Core", "CoreLib"), ("Other", "OtherLib")],
        false,
    );
}

#[test]
fn swift_visibility_local_mixed_sources_reach_app_tests() {
    assert_external_sources("swift-xcode-local-mixed-sources", &[("App", "App")], true);
}

fn assert_external_sources(fixture: &str, targets: &[(&str, &str)], synchronized: bool) {
    let interner = PathInterner::new();
    let (root, facts, builders) = xcode_edges(&interner, fixture, &["Shared/Model.swift"]);
    let model = RepoPath::resolve_os_path(&root, "Shared/Model.swift");
    let neighbor = RepoPath::resolve_os_path(&root, "Shared/Neighbor.swift");
    let scope = SwiftScope::new(&facts);
    for &(name, target) in targets {
        let tests = RepoPath::resolve_os_path(&root, &format!("Client/{name}Tests.swift"));
        let library = facts
            .packages
            .iter()
            .find_map(|p| p.targets.get(target))
            .unwrap();
        assert_eq!(!library.roots.is_empty(), synchronized);
        assert!(library.members.contains(&model));
        assert!(!scope.allows(&tests, &neighbor));
        for (builder, edges) in &builders {
            for kind in [EdgeKind::SwiftImport, EdgeKind::SwiftReference] {
                let edge = (
                    NodeId::file_in(&interner, &tests),
                    NodeId::file_in(&interner, &model),
                    kind,
                );
                assert!(edges.contains(&edge), "{builder} {kind:?} from {name}Tests");
            }
        }
    }
}

type XcodeBuilders = [(&'static str, Vec<Edge>); 2];

fn xcode_edges(
    interner: &PathInterner,
    fixture: &str,
    seeds: &[&str],
) -> (PathBuf, crate::codebase::swift::SwiftFactMap, XcodeBuilders) {
    let root = super::swift_fixture_roots::analysis_fixture_root(fixture);
    let (files, options, facts) = fixture_facts(&root);
    let scope = SwiftScope::new(&facts);
    let mut full = Vec::new();
    collect_scoped_swift_imports(&facts, &mut full, interner, &scope, || {});
    collect_scoped_swift_references(&facts, &mut full, interner, &scope);
    let mut seeded = Vec::new();
    collect_swift_seeded_edges(
        &root,
        &facts,
        &files,
        &options,
        &SwiftReverseSeeds {
            inputs: seeds
                .iter()
                .map(|path| RepoPath::resolve_os_path(&root, path))
                .collect(),
            expansion: Vec::new(),
        },
        None,
        &mut seeded,
        interner,
    );
    (root, facts, [("full", full), ("seeded", seeded)])
}
