use super::{check_with_graph, graph_plan};
use crate::forbidden_calls::tests::application;
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan, DepGraph, GraphFiles,
};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::config::v2::NoMistakesConfig;

#[test]
fn component_script_matrix() {
    crate::tests::ensure_installed();
    let root = normalize_path(
        &no_mistakes_core::test_support::rule_fixture_root("forbidden-calls")
            .with_file_name("component-matrix")
            .join("fixture"),
    );
    let files = GraphFiles::discover(&root);
    let mut failures = Vec::new();
    for traversal in ["file", "direct", "transitive"] {
        let transitive = traversal == "transitive";
        let config_for = |selector: &str| {
            let yaml = format!("roots: [{{ {selector} }}]\ntraversal: {traversal}\ntargets: [{{ global: fetch }}]\nunanalyzable: advise");
            NoMistakesConfig {
                rules: vec![application("matrix", &yaml)],
                ..Default::default()
            }
        };
        // Prepare the union of facts needed by the selectors in this column.
        let demand = config_for("callbackOf: { global: setTimeout, argument: 0 }, files: '**/*'");
        let plan = graph_plan(&demand).unwrap();
        let (graph, graph_context) = ts_fact_plan_and_context_for_plan(&root, plan);
        let mut request = CheckFactPlan {
            graph,
            graph_context,
            ..Default::default()
        };
        no_mistakes_core::codebase::rules::call_policy::configure_argument_facts(
            &root,
            &demand,
            &mut request,
        );
        let facts = collect_check_facts(&root, files.all().to_vec(), request);
        let graph = DepGraph::build_with_plan_files_config_and_facts(
            &root,
            &TsConfig {
                dir: root.clone(),
                paths_dir: root.clone(),
                ..Default::default()
            },
            plan,
            &files,
            None,
            Some(&facts),
        )
        .unwrap();
        let mut check = |selector: String, expected: Vec<(&str, usize)>, gap: Option<&str>| {
            let config = config_for(&selector);
            let result = check_with_graph(
                &root,
                &config,
                &graph,
                None,
                None,
                files.all(),
                Some(&facts),
            );
            let label = format!("{traversal} {selector}");
            let report = match result {
                Ok(report) => report,
                Err(error) => {
                    failures.push(format!("{label}: {error}"));
                    return;
                }
            };
            let actual: Vec<_> = report
                .findings
                .iter()
                .map(|f| (f.file.as_str(), f.line))
                .collect();
            if actual != expected || !report.advisories.iter().map(|a| a.file.as_str()).eq(gap) {
                failures.push(format!(
                    "{label}: {actual:?} expected {expected:?}, advisories {:?}",
                    report.advisories
                ));
            }
        };
        for ext in ["vue", "svelte", "astro"] {
            for kind in ["inline", "valid", "broken", "missing"] {
                let name = format!("{kind}.{ext}");
                let inline = kind == "inline";
                let gap = matches!(kind, "broken" | "missing");
                let site = |line| {
                    (
                        if inline { name.as_str() } else { "valid.ts" },
                        line + usize::from(inline),
                    )
                };
                // Initialization schedules the callback and calls helper, but
                // neither selected nor idle is invoked.
                let module = if transitive { vec![1, 3, 5] } else { vec![1] };
                for (selector, lines) in [
                    (format!("file: {name}"), vec![1, 2, 3, 4, 5]),
                    (format!("module: {name}"), module.clone()),
                    (
                        format!("function: {{ file: {name}, symbol: selected }}"),
                        vec![2],
                    ),
                    (
                        format!("callbackOf: {{ global: setTimeout, argument: 0 }}, files: {name}"),
                        vec![3],
                    ),
                    (
                        format!("module: load-{kind}-{ext}.ts"),
                        if transitive { module } else { vec![] },
                    ),
                ] {
                    let required = !selector.ends_with(".ts") || transitive;
                    check(
                        selector,
                        if gap {
                            vec![]
                        } else {
                            lines.into_iter().map(site).collect()
                        },
                        (gap && required).then_some(name.as_str()),
                    );
                }
            }
        }
        check(
            "function: { file: mixed.vue, symbol: local }".into(),
            vec![("mixed.vue", 2)],
            None,
        );
        check(
            "callbackOf: { global: setInterval, argument: 0 }, files: mixed.vue".into(),
            vec![("mixed.vue", 3)],
            None,
        );
        check("file: browser.astro".into(), vec![], None);
        check("module: load-browser.ts".into(), vec![], None);
        check(
            "glob: valid.vue".into(),
            (1..=5).map(|line| ("valid.ts", line)).collect(),
            None,
        );
    }
    let dependencies = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&root.join("dependencies.yml")),
        None,
    )
    .unwrap();
    assert_eq!(dependencies.len(), 1, "{dependencies:?}");
    assert_eq!(dependencies[0].file, "broken.vue");
    assert_eq!(dependencies[0].target.as_deref(), Some("unanalyzable"));
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
