use super::super::PerItemParamIndex;
use super::{incomplete_params, PropagateCtx};
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::extract::{CallableId, InvocationKind};
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, KnownCallTarget, NodeId, ResolvedCallAlternatives,
    ResolvedCallCandidate, ResolvedCallSite, ResolvedCallTarget,
};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn call_graph(root: &Path) -> DepGraph {
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        ..Default::default()
    };
    DepGraph::build_with_plan(
        root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn unrelated_parse_error_does_not_seed_incomplete_callbacks() {
    crate::tests::ensure_installed();
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/query-reached-per-item/unrelated-parse-error"),
    );
    let graph = call_graph(&root);
    assert!(graph.parse_error(&root.join("unrelated.mts")).is_some());
    assert_eq!(
        graph
            .call_sites_in_file(&root.join("src/workload.mts"))
            .len(),
        128
    );
    assert_eq!(graph.failed_call_sites().count(), 0);

    let findings = no_mistakes_core::codebase::rules::run_check(&root, None, None).unwrap();
    assert_eq!(
        findings
            .iter()
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>(),
        [("src/entry.mts", 8), ("src/entry.mts", 12)]
    );
}

#[test]
fn reachable_parse_error_seeds_incomplete_callbacks() {
    crate::tests::ensure_installed();
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/check/partial-query-callers"),
    );
    let graph = call_graph(&root);
    let forwarded: Vec<_> = graph
        .failed_call_sites()
        .filter(|site| site.file.as_ref() == root.join("forward-only.ts").as_path())
        .collect();
    assert_eq!(forwarded.len(), 1);
    assert_eq!(forwarded[0].source_callee.as_ref(), "persistEach");
    assert_eq!(
        graph
            .failed_call_sources(forwarded[0])
            .map(PathBuf::as_path)
            .collect::<Vec<_>>(),
        [root.join("broken.ts").as_path()]
    );
    let site = forwarded[0];
    let facts = collect_check_facts(
        &root,
        vec![site.file.to_path_buf(), root.join("forwarding-batch.ts")],
        CheckFactPlan {
            graph: TsFactPlan {
                value_flow: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let index = PerItemParamIndex::build(
        &root,
        &no_mistakes_core::config::v2::NoMistakesConfig::default(),
        &graph,
        &facts,
        None,
    );
    let ctx = PropagateCtx {
        repetition: &super::super::repetition::Repetition::build(
            &graph,
            &facts,
            &index.positions,
            &BTreeSet::new(),
            false,
        ),
        graph: &graph,
        callers_by_target: &index.callers_by_target,
        facts: &facts,
        file_params: &index.file_params,
        file_calls: &index.file_call_indices,
        file_eager: &index.file_eager,
        excluded_sites: &BTreeSet::new(),
        excluded: &[],
    };
    let params = incomplete_params(&ctx);
    // The wrapper passes its third argument into the second slot of persist.
    let wrapper = graph
        .resolved_call_sites()
        .iter()
        .find(|call| {
            call.file.as_ref() == root.join("forwarding-batch.ts").as_path()
                && call.source_callee.as_ref() == "persist"
        })
        .unwrap();
    let owner = (wrapper.file.to_path_buf(), wrapper.caller_id.unwrap());
    assert_eq!(
        params[&(owner.0.to_path_buf(), owner.1)]
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [0, 2]
    );

    let mut seeded = super::ParamIndices::new();
    let mut proven = super::ProofParams::default();
    let pending = super::propagate_sites(
        &ctx,
        graph.failed_call_sites(),
        &mut seeded,
        true,
        &mut proven,
    );
    assert!(!pending.is_empty() && pending.len() < graph.resolved_call_sites().len());
    assert!(!seeded.contains_key(&owner));
    let mut reference = seeded.clone();
    loop {
        let before = reference.clone();
        super::propagate_sites(
            &ctx,
            graph.resolved_call_sites(),
            &mut reference,
            false,
            &mut super::ProofParams::default(),
        );
        if reference == before {
            break;
        }
    }
    super::propagate_transitive(&ctx, &mut seeded, &mut proven);
    assert!(seeded == reference && params == reference);
    assert_eq!(
        params[&(site.file.to_path_buf(), site.caller_id.unwrap())]
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [0, 1]
    );
}

fn dispatch_site(known: Vec<ResolvedCallCandidate>, has_unknown: bool) -> ResolvedCallSite {
    ResolvedCallSite {
        file: std::sync::Arc::from(Path::new("entry.mts")),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "selected".into(),
        target: ResolvedCallTarget::Alternatives(std::sync::Arc::new(
            ResolvedCallAlternatives::new(known, has_unknown),
        )),
        extras: None,
        target_node: None,
    }
}

#[test]
fn proof_dispatch_counts_nodeless_and_unknown_alternatives() {
    let node = NodeId::callable("leaf.mts", "leaf", CallableId(1));
    let repository = ResolvedCallCandidate {
        target: KnownCallTarget::RepositoryFunction {
            file: std::sync::Arc::from(Path::new("leaf.mts")),
            scope: "leaf".into(),
        },
        node: Some(node.clone()),
    };
    let aliased_repository = ResolvedCallCandidate {
        target: KnownCallTarget::ModuleExport {
            specifier: "./leaf.mjs".into(),
            export_path: "leaf".into(),
            repository_target: Some(Box::new((
                std::sync::Arc::from(Path::new("leaf.mts")),
                "leaf".into(),
            ))),
            callable_id: Some(CallableId(1)),
        },
        node: Some(node),
    };
    let nodeless = ResolvedCallCandidate {
        target: KnownCallTarget::ModuleExport {
            specifier: "@fixture/dispatcher".into(),
            export_path: "dispatcher.callback".into(),
            repository_target: None,
            callable_id: None,
        },
        node: None,
    };

    assert!(super::complete_single_dispatch_target(&dispatch_site(
        vec![repository.clone()],
        false,
    )));
    assert!(super::complete_single_dispatch_target(&dispatch_site(
        vec![repository.clone(), aliased_repository],
        false,
    )));
    assert!(!super::complete_single_dispatch_target(&dispatch_site(
        vec![repository.clone(), nodeless],
        false,
    )));
    assert!(!super::complete_single_dispatch_target(&dispatch_site(
        vec![repository],
        true,
    )));
}
