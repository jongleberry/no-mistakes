use super::config::validate;
use super::prerequisites::require_reachable;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_resolver::TsConfig;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rules_quality::entrypoint_effect_barrier::{Allowance, Barrier, Options};
use std::path::PathBuf;

fn base_options() -> Options {
    Options {
        entrypoints: vec!["src/handlers/**/*.mts".to_string()],
        effects: vec!["postgres".to_string()],
        barriers: vec![Barrier {
            module: "@fixture/cache".to_string(),
            export: "cached".to_string(),
        }],
        allow: Vec::new(),
    }
}

fn assert_invalid(options: Options, expected: &str) {
    let error = validate(&options, &NoMistakesConfig::default()).unwrap_err();
    assert!(error.to_string().contains(expected), "{error}");
}

#[test]
fn validate_rejects_empty_entrypoints() {
    let mut options = base_options();
    options.entrypoints.clear();
    assert_invalid(options, "entrypoints must select at least one handler file");
}

#[test]
fn validate_rejects_empty_effects() {
    let mut options = base_options();
    options.effects.clear();
    assert_invalid(options, "effects must select at least one configured effect kind");
}

#[test]
fn validate_rejects_empty_barriers() {
    let mut options = base_options();
    options.barriers.clear();
    assert_invalid(options, "barriers must name at least one barrier function");
}

#[test]
fn validate_rejects_blank_entrypoint_patterns() {
    let mut options = base_options();
    options.entrypoints.push("  ".to_string());
    assert_invalid(options, "entrypoints require non-empty glob patterns");
}

#[test]
fn validate_rejects_blank_barrier_selectors() {
    let mut options = base_options();
    options.barriers.push(Barrier {
        module: " ".to_string(),
        export: "cached".to_string(),
    });
    assert_invalid(options, "barriers require non-empty module and export");
}

#[test]
fn validate_rejects_empty_allow_file() {
    let mut options = base_options();
    options.allow.push(Allowance {
        file: String::new(),
        function: None,
        callee: None,
        line: None,
    });
    assert_invalid(options, "allow entries require a non-empty file");
}

#[test]
fn validate_rejects_unknown_effect_kind() {
    assert_invalid(base_options(), "unknown effects kind `postgres`");
}

fn isolation_graph() -> (PathBuf, DepGraph) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-consumer-isolation"),
    );
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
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
    (root, graph)
}

#[test]
fn require_reachable_reports_parse_errors_and_accepts_clean_files() {
    let (root, graph) = isolation_graph();
    let broken = root.join("broken.ts");
    assert!(
        graph.parse_error(&broken).is_some(),
        "fixture broken.ts must parse with an error"
    );
    let result = require_reachable(&graph, [broken.as_path()].into_iter(), None);
    assert!(result.is_err());
    let clean = root.join("query-entry.ts");
    let result = require_reachable(&graph, [clean.as_path()].into_iter(), None);
    assert!(result.is_ok());
}
