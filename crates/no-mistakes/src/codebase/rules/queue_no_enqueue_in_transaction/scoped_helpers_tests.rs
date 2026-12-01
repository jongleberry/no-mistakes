use super::local_targets;
use crate::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, KnownCallTarget, ResolvedCallAlternatives, ResolvedCallCandidate,
    ResolvedCallTarget,
};
use crate::codebase::dependencies::TsConfig;
use crate::codebase::ts_resolver::normalize_path;

#[test]
fn returns_each_same_file_callable_at_a_known_alternative_site() {
    let root = normalize_path(
        &crate::test_support::rule_fixture_root("queue-no-enqueue-in-transaction")
            .join("scoped-handles"),
    );
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            ..Default::default()
        },
    )
    .unwrap();
    let file = root.join("src/local-helpers.ts");
    let sites = graph.call_sites_in_file(&file);
    let mut candidates = Vec::new();
    let mut expected = Vec::new();
    let mut site = sites
        .iter()
        .find(|site| site.source_callee == "queueReceipt")
        .unwrap()
        .clone();
    for name in ["queueReceipt", "receiptLabel"] {
        let known = sites
            .iter()
            .find(|site| site.source_callee == name)
            .unwrap();
        let ResolvedCallTarget::RepositoryFunction { file, scope } = &known.target else {
            panic!("expected a local callable for {name}: {known:?}");
        };
        expected.extend(local_targets(file, known));
        candidates.push(ResolvedCallCandidate {
            target: KnownCallTarget::RepositoryFunction {
                file: file.clone(),
                scope: scope.clone(),
            },
            node: known.target_node.clone(),
        });
    }
    site.target =
        ResolvedCallTarget::Alternatives(ResolvedCallAlternatives::new(candidates, false).into());
    site.target_node = None;
    assert_eq!(expected.len(), 2);
    expected.sort_unstable();
    let mut actual: Vec<_> = local_targets(&file, &site).collect();
    actual.sort_unstable();
    assert_eq!(actual, expected);
}
