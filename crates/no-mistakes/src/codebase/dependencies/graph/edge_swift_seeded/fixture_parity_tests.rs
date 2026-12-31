use super::*;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn reverse_closure(
    edges: &[Edge],
    seed: &Path,
) -> (BTreeSet<PathBuf>, BTreeMap<PathBuf, (PathBuf, EdgeKind)>) {
    let mut reverse: BTreeMap<PathBuf, Vec<(PathBuf, EdgeKind)>> = BTreeMap::new();
    for (from, to, kind) in edges {
        if let (Some(from_path), Some(to_path)) = (from.as_file(), to.as_file()) {
            reverse
                .entry(to_path.to_path_buf())
                .or_default()
                .push((from_path.to_path_buf(), *kind));
        }
    }
    for neighbors in reverse.values_mut() {
        neighbors.sort_by(|(a, ka), (b, kb)| a.cmp(b).then_with(|| ka.sort_key().cmp(&kb.sort_key())));
        neighbors.dedup();
    }
    let mut visited = BTreeSet::from([seed.to_path_buf()]);
    let mut parents = BTreeMap::new();
    let mut queue = VecDeque::from([seed.to_path_buf()]);
    while let Some(curr) = queue.pop_front() {
        if let Some(neighbors) = reverse.get(&curr) {
            for (next, kind) in neighbors {
                if visited.insert(next.clone()) {
                    parents.insert(next.clone(), (curr.clone(), *kind));
                    queue.push_back(next.clone());
                }
            }
        }
    }
    (visited, parents)
}

fn swift_edge_kinds() -> [EdgeKind; 5] {
    [
        EdgeKind::SwiftImport,
        EdgeKind::SwiftReference,
        EdgeKind::SwiftPackageDependency,
        EdgeKind::RouteRef,
        EdgeKind::HttpCall,
    ]
}

fn assert_fixture_parity(root: &Path, config: Option<&Path>) {
    let snapshot = VisiblePathSnapshot::new(root);
    let visible = snapshot.paths_for(root);
    let all_files = discover_files_from_visible(root, &[], &visible);
    let options = graph_config_options_with_config(root, config).expect("fixture config");
    let facts = crate::codebase::swift::collect_swift_facts_with_config(
        root,
        &all_files,
        &options.swift_packages,
        options.swift_toolchain_version.as_deref(),
        &options.swift_xcode,
        None,
    );
    assert!(
        !facts.files.is_empty(),
        "fixture {} must collect Swift facts",
        root.display()
    );
    let interner = PathInterner::new();
    let mut full = Vec::new();
    collect_swift_import_edges(&facts, &mut full, &interner);
    collect_swift_reference_edges(&facts, &mut full, &interner);
    collect_swift_package_edges(&facts, &mut full, &interner);
    collect_swift_manifest_edges(&facts, &all_files, &mut full, &interner);
    collect_swift_route_edges(root, &facts, &options, &mut full, &interner);

    let mut seeds: Vec<PathBuf> = facts.files.keys().cloned().collect();
    for path in &all_files {
        let is_manifest = crate::codebase::swift::is_swift_manifest_file(path)
            || crate::codebase::swift::is_xcode_manifest_path(path)
            || path.file_name().and_then(|n| n.to_str()) == Some("Package.resolved");
        if is_manifest {
            seeds.push(path.clone());
        }
    }
    seeds.sort();
    seeds.dedup();

    for seed in &seeds {
        let mut seeded = Vec::new();
        collect_swift_seeded_edges(
            root,
            &facts,
            &all_files,
            &options,
            &SwiftReverseSeeds { inputs: vec![seed.clone()], expansion: Vec::new() },
            &mut seeded,
            &interner,
        );
        let kinds = swift_edge_kinds();
        let full_swift: Vec<Edge> = full
            .iter()
            .filter(|(_, _, kind)| kinds.contains(kind))
            .cloned()
            .collect();
        let (full_reachable, full_parents) = reverse_closure(&full_swift, seed);
        let (seeded_reachable, seeded_parents) = reverse_closure(&seeded, seed);
        assert_eq!(
            seeded_reachable, full_reachable,
            "reverse closure mismatch in {} for seed {}",
            root.display(),
            seed.display()
        );
        assert_eq!(
            seeded_parents, full_parents,
            "reverse BFS tree mismatch in {} for seed {}",
            root.display(),
            seed.display()
        );
    }

    // Several expansion seeds together: every seed must keep its complete
    // reverse closure. A shared traversal that marks all seeds visited up
    // front loses the edges between a seed and the files it shares with
    // another seed's closure, so the closure from some seeds shrinks.
    if seeds.len() > 1 {
        let group: Vec<PathBuf> = seeds.iter().take(4).cloned().collect();
        let kinds = swift_edge_kinds();
        let full_swift: Vec<Edge> = full
            .iter()
            .filter(|(_, _, kind)| kinds.contains(kind))
            .cloned()
            .collect();
        let mut seeded = Vec::new();
        collect_swift_seeded_edges(
            root,
            &facts,
            &all_files,
            &options,
            &SwiftReverseSeeds {
                inputs: vec![group[0].clone()],
                expansion: group[1..].to_vec(),
            },
            &mut seeded,
            &interner,
        );
        for seed in &group {
            let (full_reachable, _) = reverse_closure(&full_swift, seed);
            let (seeded_reachable, _) = reverse_closure(&seeded, seed);
            assert_eq!(
                seeded_reachable, full_reachable,
                "multi-seed reverse closure mismatch in {} for seed {}",
                root.display(),
                seed.display()
            );
        }
    }
}

fn plan_fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(name),
    )
}

fn analysis_fixture_root(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn seeded_edges_match_full_builders_on_saved_swift_fixtures() {
    for root in [
        plan_fixture_root("swift-plan-graph-scope"),
        plan_fixture_root("swift-plan-graph-bounce-shared-parent"),
        plan_fixture_root("swift-plan-graph-bounce-seed-to-seed"),
        plan_fixture_root("swift-membership"),
        plan_fixture_root("swift-prefix-packages"),
        plan_fixture_root("swift-cross-package-target-visibility"),
        plan_fixture_root("swift-resolved-plan").join("fixture"),
    ] {
        assert_fixture_parity(&root, None);
    }
    let scope = plan_fixture_root("swift-plan-graph-scope");
    for config in [
        "swift-route-bounce.no-mistakes.yml",
        "kafka.no-mistakes.yml",
        "no-http-client.no-mistakes.yml",
    ] {
        assert_fixture_parity(&scope, Some(&scope.join(config)));
    }
}

#[test]
fn seeded_edges_match_full_builders_on_saved_xcode_fixtures() {
    for root in [
        analysis_fixture_root("swift-xcode-inferred-plan"),
        analysis_fixture_root("swift-xcode-shared-project-workspaces"),
    ] {
        assert_fixture_parity(&root, None);
    }
}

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
        &root, &files, &options.swift_packages, None, &options.swift_xcode, None,
    );
    let from = root.join(format!("packages/mobile/{src}/Consumer.swift"));
    let to = root.join(format!("packages/ui/{dst}/Value.swift"));
    assert_eq!(facts.files[&from].target.as_deref(), Some(primary));
    assert_eq!(facts.files[&to].target.as_deref(), Some(owner));
    let interner = PathInterner::new();
    let edge = (NodeId::file_in(&interner, &from), NodeId::file_in(&interner, &to), EdgeKind::SwiftReference);
    let mut full = Vec::new();
    collect_swift_reference_edges(&facts, &mut full, &interner);
    assert!(full.contains(&edge), "full builder");
    let mut seeded = Vec::new();
    collect_swift_seeded_edges(
        &root, &facts, &files, &options,
        &SwiftReverseSeeds { inputs: vec![to.clone()], expansion: Vec::new() },
        &mut seeded, &interner,
    );
    assert!(seeded.contains(&edge), "seeded builder");
    let query = ReferenceFacts::Swift(&facts);
    let linked = query.linked_sources_map(&Default::default(), None);
    let users = query.reference_files(&to, name, &linked[&to], &mut Default::default(), None);
    assert_eq!(users, BTreeSet::from([from]));
}
