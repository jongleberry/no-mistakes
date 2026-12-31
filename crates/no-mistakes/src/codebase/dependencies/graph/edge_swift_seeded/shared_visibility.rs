use super::swift_fixture_roots::plan_fixture_root;
use super::*;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_invocation::RepoPath;

#[test]
fn swift_shared_visibility_source_uses_secondary_dependency() {
    assert_shared_reference("Shared", "Basic", "Single", "Models", "PublicModel");
}

#[test]
fn swift_shared_visibility_declaration_is_in_secondary_product_target() {
    assert_shared_reference("Single", "Single", "Shared", "InternalUI", "PublicWidget");
}

fn assert_shared_reference(src: &str, primary: &str, dst: &str, owner: &str, name: &str) {
    let root = plan_fixture_root("swift-shared-visibility");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_files_from_visible(&root, &[], &snapshot.paths_for(&root));
    let options = graph_config_options_with_config(&root, None).expect("fixture config");
    let facts = crate::codebase::swift::collect_swift_facts_with_config(
        &root,
        &files,
        &options.swift_packages,
        None,
        &options.swift_xcode,
        None,
    );
    let from = RepoPath::resolve_os_path(&root, &format!("packages/mobile/{src}/Consumer.swift"));
    let to = RepoPath::resolve_os_path(&root, &format!("packages/ui/{dst}/Value.swift"));
    assert_eq!(facts.files[&from].target.as_deref(), Some(primary));
    assert_eq!(facts.files[&to].target.as_deref(), Some(owner));
    let interner = PathInterner::new();
    let edge = (
        NodeId::file_in(&interner, &from),
        NodeId::file_in(&interner, &to),
        EdgeKind::SwiftReference,
    );
    let mut full = Vec::new();
    collect_swift_reference_edges(&facts, &mut full, &interner);
    assert!(full.contains(&edge), "full builder");
    let mut seeded = Vec::new();
    collect_swift_seeded_edges(
        &root,
        &facts,
        &files,
        &options,
        &SwiftReverseSeeds {
            inputs: vec![to.clone()],
            expansion: Vec::new(),
        },
        &mut seeded,
        &interner,
    );
    assert!(seeded.contains(&edge), "seeded builder");
    let query = ReferenceFacts::Swift(&facts);
    let linked = query.linked_sources_map(&Default::default(), None);
    let users = query.reference_files(&to, name, &linked[&to], &mut Default::default(), None);
    assert_eq!(users, BTreeSet::from([from]));

    // Both files have a reachable secondary target. Only the local widget
    // declares a visible method with this name.
    if name == "PublicWidget" {
        let shadow = RepoPath::resolve_os_path(&root, "packages/mobile/Shared/Consumer.swift");
        let method = "localWidgetLabel";
        assert!(facts.files[&shadow].references.iter().any(|r| r == method));
        let hidden = (
            NodeId::file_in(&interner, &shadow),
            NodeId::file_in(&interner, &to),
            EdgeKind::SwiftReference,
        );
        assert!(!full.contains(&hidden));
        assert!(!seeded.contains(&hidden));
        assert!(query
            .reference_files(&to, method, &linked[&to], &mut Default::default(), None)
            .is_empty());
    }
}

#[test]
fn swift_visibility_mixed_xcode_sources_keep_import_and_reference_edges() {
    let root = super::swift_fixture_roots::analysis_fixture_root("swift-xcode-mixed-members");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_files_from_visible(&root, &[], &snapshot.paths_for(&root));
    let options = graph_config_options_with_config(&root, None).expect("fixture config");
    let facts = crate::codebase::swift::collect_swift_facts_with_config(
        &root,
        &files,
        &options.swift_packages,
        None,
        &options.swift_xcode,
        None,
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

    let interner = PathInterner::new();
    let scope = SwiftScope::new(&facts);
    let mut full = Vec::new();
    collect_scoped_swift_imports(&facts, &mut full, &interner, &scope, || {});
    collect_scoped_swift_references(&facts, &mut full, &interner, &scope);
    let mut seeded = Vec::new();
    collect_swift_seeded_edges(
        &root,
        &facts,
        &files,
        &options,
        &SwiftReverseSeeds {
            inputs: vec![explicit.clone(), synced.clone()],
            expansion: Vec::new(),
        },
        &mut seeded,
        &interner,
    );
    for (builder, edges) in [("full", full), ("seeded", seeded)] {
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
fn swift_visibility_unqualified_product_with_unread_name_keeps_local_package_open() {
    let root = plan_fixture_root("swift-shared-visibility");
    let snapshot = VisiblePathSnapshot::new(&root);
    let files = discover_files_from_visible(&root, &[], &snapshot.paths_for(&root));
    let options = graph_config_options_with_config(&root, None).expect("fixture config");
    let mut facts = crate::codebase::swift::collect_swift_facts_with_config(
        &root,
        &files,
        &options.swift_packages,
        None,
        &options.swift_xcode,
        None,
    );
    for pkg in &mut facts.packages {
        if let Some(target) = pkg.targets.get_mut("Extended") {
            assert!(target.product_packages.remove("PublicUI").is_some());
        }
        if pkg.products.remove("PublicUI").is_some() {
            pkg.has_unread_products = true;
        }
    }
    let source = RepoPath::resolve_os_path(&root, "packages/mobile/Shared/Consumer.swift");
    let declaration = RepoPath::resolve_os_path(&root, "packages/ui/Single/Value.swift");
    let scope = SwiftScope::new(&facts);
    assert!(scope.allows(&source, &declaration));
    assert!(scope.target_visible(&source, &declaration));
}
