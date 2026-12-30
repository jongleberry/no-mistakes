mod bodies;
mod catalog_identity_edges;
mod catalog_resolution;
mod column_bounds;
mod fixture_configs;
mod issue_3397_reopen;
mod issue_3433;
mod pin_query_reads;
mod prepared_inputs;
mod rejecting_having_projection;
mod suppression;
mod wrapped_suppression;

use super::check_with_files;
use super::RULE_ID;
use no_mistakes_core::codebase::postgres::{SchemaCatalog, SqlBoundFact};
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn offenders(fact: &SqlBoundFact, catalog: &SchemaCatalog) -> Vec<super::evaluate::Offender> {
    super::evaluate::offenders_with_views(fact, catalog, &super::view_bounds::ViewBounds::default())
}

fn catalog() -> SchemaCatalog {
    let root = fixture_root();
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(
        &root.join("schema.json"),
    ));
    SchemaCatalog::load(&root, "schema.json", &sources).unwrap()
}

pub(super) fn fixture_root() -> PathBuf {
    no_mistakes_core::test_support::rule_fixture_root("postgres-bounded-statements")
}

fn config(yaml: &str) -> NoMistakesConfig {
    NoMistakesConfig {
        rules: vec![RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(RuleScope::Repository),
            options: crate::tests::fixture_rule_options(yaml),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn body_policy_yaml_probes_match_materialized_bodies_settings() {
    for (name, requested, advice) in [
        ("ignore", false, false),
        ("advise", true, true),
        ("require-bound", true, true),
        ("report", true, false),
        ("!ignore null", false, false),
        ("!advise null", true, true),
        ("!report null", true, false),
    ] {
        let value: no_mistakes_core::config::v2::schema::RuleOptions =
            serde_yaml::from_str(&format!("materializedBodies: {name}")).unwrap();
        assert_eq!(
            no_mistakes_core::codebase::rules::postgres_bounded_statements::body_bounds_requested(
                &value
            ),
            requested,
            "{name}"
        );
        assert_eq!(super::body_advice_requested(&value), advice, "{name}");
    }
    for raw in ["{}", "materializedBodies: unexpected"] {
        let value: no_mistakes_core::config::v2::schema::RuleOptions =
            serde_yaml::from_str(raw).unwrap();
        assert!(
            !no_mistakes_core::codebase::rules::postgres_bounded_statements::body_bounds_requested(
                &value
            ),
            "{raw}"
        );
        assert!(!super::body_advice_requested(&value), "{raw}");
    }
}
