use super::options::{Allowance, Barrier, Options};
use super::prerequisites::require_reachable;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use no_mistakes_core::codebase::ts_resolver::TsConfig;
use no_mistakes_core::config::v2::NoMistakesConfig;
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
    let error = super::config::validate(&options, &NoMistakesConfig::default()).unwrap_err();
    assert!(error.to_string().contains(super::RULE_ID), "{error}");
    assert!(error.to_string().contains(expected), "{error}");
}

#[test]
fn validate_rule_rejects_empty_rule_options() {
    let rule = no_mistakes_core::config::v2::schema::RuleDef {
        rule: super::RULE_ID.to_string(),
        ..Default::default()
    };
    let error = super::validate_rule(&rule, &NoMistakesConfig::default()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("entrypoints must select at least one handler file"),
        "{error}"
    );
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
    assert_invalid(
        options,
        "effects must select at least one configured effect kind",
    );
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
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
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

#[test]
fn options_decode_full_yaml() {
    let options: Options = serde_yaml::from_str(
        "entrypoints: [\"src/handlers/**\"]\neffects: [postgres]\nbarriers:\n  - module: src/gate\n    export: gated\nallow: []\n",
    )
    .unwrap();
    assert_eq!(options.entrypoints, ["src/handlers/**"]);
    assert_eq!(options.effects, ["postgres"]);
    assert_eq!(options.barriers.len(), 1);
    assert_eq!(options.barriers[0].module, "src/gate");
    assert_eq!(options.barriers[0].export, "gated");
}

#[test]
fn options_default_decode_is_empty() {
    let options: Options = serde_yaml::from_str("{}").unwrap();
    assert!(options.entrypoints.is_empty());
    assert!(options.effects.is_empty());
    assert!(options.barriers.is_empty());
    assert!(options.allow.is_empty());
}

#[test]
fn options_reject_unknown_fields() {
    assert!(serde_yaml::from_str::<Options>("unknownKey: 1").is_err());
    assert!(serde_yaml::from_str::<Options>(
        "barriers:\n  - module: m\n    export: e\n    extra: 1\n"
    )
    .is_err());
}
