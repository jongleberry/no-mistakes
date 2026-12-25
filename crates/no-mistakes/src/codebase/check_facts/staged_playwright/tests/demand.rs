use super::*;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_source::facts::TsFactPlan;
use std::collections::BTreeSet;
use std::sync::Arc;

const SCOPED: &[&str] = &["src/scoped.ts", "src/scoped.spec.ts"];
const GRAPH: &[&str] = &[
    "src/scoped.ts",
    "src/scoped.spec.ts",
    "graph/entry.ts",
    "graph/leaf.ts",
    "graph/visible.tsx",
];

#[test]
fn direct_selectors_do_not_upgrade_for_unrelated_visible_text() {
    let mut playwright = PlaywrightFactPlan::default();
    add_test(&mut playwright, "src/scoped.spec.ts", TestPolicy::default());

    let facts = collect_facts(SCOPED, GRAPH, CheckFactPlan::default(), playwright);

    assert!(facts.graph_plan().is_empty());
    assert_eq!(facts.stats.files_parsed, 1);
    assert!(facts.ts.contains_key(&root().join("src/scoped.spec.ts")));
    assert!(!facts.ts.contains_key(&root().join("graph/visible.tsx")));
    assert!(!facts
        .ts
        .get(&root().join("src/scoped.spec.ts"))
        .expect("scoped test facts")
        .ts
        .imports
        .is_empty());
}

#[test]
fn eligible_text_locator_upgrades_every_graph_file_once() {
    let graph = [
        "src/scoped.ts",
        "graph/entry.ts",
        "graph/leaf.ts",
        "graph/graph.spec.ts",
    ];
    let mut playwright = PlaywrightFactPlan::default();
    add_test(
        &mut playwright,
        "graph/graph.spec.ts",
        TestPolicy::default(),
    );

    let facts = collect_facts(
        &["src/scoped.ts"],
        &graph,
        CheckFactPlan::default(),
        playwright,
    );

    assert!(facts.graph_plan().covers(TsFactPlan {
        imports: true,
        ..TsFactPlan::default()
    }));
    assert_eq!(facts.stats.files_parsed, graph.len());
    assert_eq!(facts.stats.files_discovered, graph.len());
    for path in paths(&graph) {
        assert!(
            facts.get_ts_facts(&path).is_some(),
            "missing {}",
            path.display()
        );
    }
}

#[test]
fn skipped_and_teardown_only_locators_do_not_upgrade_imports() {
    let mut playwright = PlaywrightFactPlan::default();
    add_test(
        &mut playwright,
        "tests/skipped.spec.ts",
        TestPolicy::default(),
    );

    let facts = collect_facts(
        &["src/scoped.ts"],
        &["src/scoped.ts", "graph/entry.ts"],
        CheckFactPlan::default(),
        playwright,
    );

    assert!(facts.graph_plan().is_empty());
    assert_eq!(facts.stats.files_parsed, 1);
    assert!(!facts.ts.contains_key(&root().join("graph/entry.ts")));
}

#[test]
fn route_only_variant_caches_urls_without_upgrading_text_imports() {
    let mut playwright = PlaywrightFactPlan::default();
    playwright.add_file(PlaywrightFactSelection {
        path: root().join("tests/route-text.spec.ts"),
        navigation_helpers: &[],
        selector_wrappers: &[],
        selector_attributes: &["data-testid".to_string()],
        component_selector_attributes: &BTreeMap::new(),
        html_ids: false,
        test_id_attributes: &["data-testid".to_string()],
        policy: TestPolicy::default(),
        demands_text_imports: false,
    });

    let facts = collect_facts(
        &[],
        &["tests/route-text.spec.ts", "graph/entry.ts"],
        CheckFactPlan::default(),
        playwright,
    );
    let cached = facts.ts[&root().join("tests/route-text.spec.ts")]
        .playwright
        .as_ref()
        .unwrap()
        .all()
        .pop()
        .unwrap();

    assert!(facts.graph_plan().is_empty());
    assert_eq!(facts.stats.files_parsed, 1);
    assert_eq!(cached.urls()[0].value, "/route-only");
    assert!(!cached.text_locators().is_empty());
    assert!(!facts.ts.contains_key(&root().join("graph/entry.ts")));
}

// A Playwright setup that cannot load leaves no app sources and no graph plan,
// so each demand alone decides which ordinary files are collected (#8570).
const ORDINARY: &[&str] = &["src/scoped.ts", "graph/entry.ts"];

/// Collect with an empty Playwright plan and return the parsed `ORDINARY` files.
fn parsed(plan: CheckFactPlan) -> Vec<&'static str> {
    let facts = collect_facts(ORDINARY, ORDINARY, plan, PlaywrightFactPlan::default());
    let parsed = ORDINARY
        .iter()
        .copied()
        .filter(|name| {
            facts
                .ts
                .get(&root().join(name))
                .is_some_and(|facts| facts.parsed)
        })
        .collect::<Vec<_>>();
    assert_eq!(facts.stats.files_parsed, parsed.len());
    parsed
}

fn only(name: &str) -> Arc<BTreeSet<PathBuf>> {
    Arc::new(paths(&[name]).into_iter().collect())
}

#[test]
fn a_run_without_a_demand_parses_no_ordinary_file() {
    assert!(parsed(CheckFactPlan::default()).is_empty());
    // Demands that name no file in the run add no parse either.
    assert!(parsed(CheckFactPlan {
        raw_source: true,
        raw_source_paths: crate::codebase::check_facts::FamilyPathScope::Only(only("none.ts")),
        lint_suppression_paths: only("none.ts"),
        production_import_paths: only("none.ts"),
        ..Default::default()
    })
    .is_empty());
}

#[test]
fn a_path_demand_parses_only_its_own_files() {
    for plan in [
        CheckFactPlan {
            lint_suppression_paths: only("src/scoped.ts"),
            ..Default::default()
        },
        CheckFactPlan {
            production_import_paths: only("src/scoped.ts"),
            ..Default::default()
        },
    ] {
        assert_eq!(parsed(plan), ["src/scoped.ts"]);
    }
}

#[test]
fn a_boundary_demand_parses_every_ordinary_file() {
    let plan = CheckFactPlan {
        server_route_client_boundary: true,
        ..Default::default()
    };
    assert_eq!(parsed(plan), ORDINARY);
}
