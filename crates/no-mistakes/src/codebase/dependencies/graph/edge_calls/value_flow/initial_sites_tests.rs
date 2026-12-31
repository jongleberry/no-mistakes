use super::*;
use crate::codebase::analysis_session::PathInterner;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_resolver::{normalize_path, TsConfig};

#[cfg(feature = "test-instrumentation")]
thread_local! {
    static INITIAL_SITE_CLONES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(feature = "test-instrumentation")]
pub(super) fn record_clone() {
    INITIAL_SITE_CLONES.set(INITIAL_SITE_CLONES.get() + 1);
}

fn graph() -> DepGraph {
    let saved = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/call-site-assembly/fixture");
    let fixture = crate::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
    DepGraph::build_with_plan(
        &root,
        &TsConfig { dir: root.clone(), paths: vec![], paths_dir: root.clone(), base_url: None },
        GraphBuildPlan { calls: true, imports: true, ..GraphBuildPlan::default() },
    ).unwrap()
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn initial_resolutions_capture_only_admitted_occurrences() {
    let sites = graph().resolved_call_sites().to_vec();
    INITIAL_SITE_CLONES.set(0);
    let (indexes, originals) = initial_sites(&sites, [1, 5, 9].into_iter());
    assert_eq!(indexes, [1, 5, 9]);
    for (&index, snapshot) in indexes.iter().zip(&originals) {
        let mut restored = sites[index].clone();
        restored.target = ResolvedCallTarget::Unknown;
        restored.target_node = None;
        reset_resolution(&mut restored, snapshot);
        assert_eq!(restored, sites[index]);
    }
    assert_eq!(INITIAL_SITE_CLONES.get(), 3);
    assert_eq!(originals.capacity(), 3);
    assert!(originals.len() < sites.len());
    INITIAL_SITE_CLONES.set(0);
    let (indexes, originals) = initial_sites(&sites, std::iter::empty());
    assert!(indexes.is_empty());
    assert!(originals.is_empty());
    assert_eq!(originals.capacity(), 0);
    assert_eq!(INITIAL_SITE_CLONES.get(), 0);
}

#[test]
fn dense_work_ids_mutate_their_physical_occurrences_across_gaps() {
    let mut sites = graph().resolved_call_sites().to_vec();
    let mut expected = sites.clone();
    expected[1].source_callee = format!("{}.changed", expected[1].source_callee).into();
    expected[9].source_callee = format!("{}.changed", expected[9].source_callee).into();
    let selected = selected_sites(&mut sites, &[0, 2], &[1, 5, 9]);
    assert_eq!(selected.iter().map(|(id, _)| *id).collect::<Vec<_>>(), [0, 2]);
    for (_, site) in selected { site.source_callee = format!("{}.changed", site.source_callee).into(); }
    assert_eq!(sites, expected);
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn known_callers_still_supply_callback_arguments_without_original_copies() {
    INITIAL_SITE_CLONES.set(0);
    let graph = graph();
    let copies = INITIAL_SITE_CLONES.get();
    let sites = graph.resolved_call_sites();
    assert!(copies > 0 && copies < sites.len(), "copies={copies}, sites={}", sites.len());
    let callback = sites.iter().find(|site| site.source_callee.as_ref() == "callback").unwrap();
    assert!(callback.target_nodes().any(|node| {
        matches!(node, NodeId::Symbol { symbol, .. } if symbol.as_ref() == "sink")
    }), "known callers must remain in incoming argument facts: {callback:?}");
}

#[test]
fn parameter_dependencies_require_invocations_with_canonical_callable_ids() {
    let graph = graph();
    let mut site = graph.resolved_call_sites().iter()
        .find(|site| site.source_callee.as_ref() == "importedSink").unwrap().clone();
    assert_eq!(function_keys(&site).count(), 1);
    site.invocation = InvocationKind::Membership;
    assert_eq!(function_keys(&site).count(), 0);
    site.invocation = InvocationKind::Call;
    site.target_node = Some(Box::new(NodeId::symbol(&site.file, "sink")));
    assert_eq!(function_keys(&site).count(), 0);
    site.target_node = Some(Box::new(NodeId::file(&site.file)));
    assert_eq!(function_keys(&site).count(), 0);
}

#[test]
fn initial_resolution_resets_each_optional_field_and_preserves_source() {
    let graph = graph();
    let known = graph.resolved_call_sites().iter()
        .find(|site| site.source_callee.as_ref() == "importedSink").unwrap();
    let mut plain = known.clone();
    plain.target = ResolvedCallTarget::Unknown;
    plain.target_node = None;
    assert!(InitialResolution::capture(&plain).extras.is_none());
    let mut cases = vec![plain.clone(); 4];
    cases[0].extras_mut().alternatives.push(known.clone());
    cases[1].extras_mut().typed_from.push(("db".into(), "Query".into()));
    cases[2].extras_mut().returned_from.push(("db".into(), "make".into()));
    cases[3].extras_mut().returned_member_from.push(("db".into(), "make".into(), "read".into()));

    for mut expected in cases {
        let snapshot = InitialResolution::capture(&expected);
        assert!(snapshot.extras.is_some());
        let mut current = known.clone();
        current.source_callee = format!("{}.changed", current.source_callee).into();
        expected.source_callee.clone_from(&current.source_callee);
        let previous = reset_resolution(&mut current, &snapshot);
        assert_eq!(previous, (known.target.clone(), known.target_node.clone()));
        assert_eq!(current, expected);
        reset_resolution(&mut current, &InitialResolution::capture(&plain));
        current.source_callee.clone_from(&plain.source_callee);
        assert_eq!(current, plain);
    }
}

#[test]
fn initial_resolution_retains_canonical_nodes_for_edge_removal() {
    let interner = PathInterner::new();
    let graph = graph();
    let known = graph.resolved_call_sites().iter()
        .find(|site| site.source_callee.as_ref() == "importedSink").unwrap();
    let mut choice = known.clone();
    choice.target_node = None;
    choice.set_alternatives(vec![known.clone(), known.clone()]);
    choice.target = super::super::super::choice_targets::target(&interner, choice.alternatives());
    for original in [known, &choice] {
        let snapshot = InitialResolution::capture(original);
        assert_eq!(snapshot.target_nodes().len(), 1);
        assert!(snapshot.target_nodes().eq(original.target_nodes()));
        let mut refined = known.clone();
        reset_resolution(&mut refined, &snapshot);
        assert_eq!(&refined, original);
    }
}
