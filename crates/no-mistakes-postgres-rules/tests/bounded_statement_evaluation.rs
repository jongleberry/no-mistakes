#[path = "bounded_statements/domain_rows_precedence.rs"]
mod domain_rows_precedence;
#[path = "bounded_statements/issue_3116.rs"]
mod issue_3116;
#[path = "bounded_statements/issue_3151.rs"]
mod issue_3151;
#[path = "bounded_statements/issue_3151_real.rs"]
mod issue_3151_real;
#[path = "bounded_statements/issue_3394.rs"]
mod issue_3394;
#[path = "bounded_statements/issue_3396.rs"]
mod issue_3396;
#[path = "bounded_statements/issue_3436.rs"]
mod issue_3436;
#[path = "bounded_statements/issue_3437.rs"]
mod issue_3437;
#[path = "bounded_statements/issue_3452.rs"]
mod issue_3452;
#[path = "bounded_statements/issue_6181.rs"]
mod issue_6181;
#[path = "bounded_statements/recursive_depth.rs"]
mod recursive_depth;
#[path = "bounded_statements/view_key_evidence.rs"]
mod view_key_evidence;

use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog, SqlBoundFact};
use no_mistakes_postgres_rules::bounded_statements::{
    evaluate::{offenders_with_views, Offender},
    view_bounds::ViewBounds,
};
use std::path::{Path, PathBuf};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-bounded-statements/fixture")
}

fn offenders(fact: &SqlBoundFact, catalog: &SchemaCatalog) -> Vec<Offender> {
    offenders_with_views(fact, catalog, &ViewBounds::default())
}

fn load_catalog(path: &Path) -> SchemaCatalog {
    SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn prepared_keys_preserve_reversed_chains_and_unseeded_cycles() {
    // The 256-step scripts overflow the CLI's 1MB Windows stack, so this
    // in-process count is the check that those chains stay bounded or report
    // one finding per cycle step.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/postgres-bounds");
    for size in [16, 64, 256] {
        let name = format!("catalog-{size}.json");
        let catalog = load_catalog(&root.join(&name));
        for kind in ["reversed", "cycle"] {
            let sql = std::fs::read_to_string(root.join(format!("{kind}-{size}.sql"))).unwrap();
            let facts = extract_sql_statement_facts(&sql);
            assert!(!facts.parse_failed, "{kind}/{size}");
            assert!(!facts.bounds.is_empty(), "{kind}/{size}");
            let found: Vec<_> = facts
                .bounds
                .iter()
                .flat_map(|fact| offenders(fact, &catalog))
                .collect();
            assert_eq!(
                found.len(),
                if kind == "cycle" { size } else { 0 },
                "{kind}/{size}"
            );
        }
    }
}
