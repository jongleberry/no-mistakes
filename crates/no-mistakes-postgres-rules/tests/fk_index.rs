use no_mistakes_postgres_rules::fk_index::{self, Options};
use no_mistakes_postgres_rules::HistoryCache;
use no_mistakes_postgres_sql::{extract_migration_facts, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct FsSources;

impl RuleSources for FsSources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        std::fs::read_to_string(path)
            .map(Arc::<str>::from)
            .map_err(Arc::new)
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>> {
        self.read_path(path)
    }
}

fn load_scenario(scenario: &str) -> (PathBuf, SqlSchemaFileFacts) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-fk-index/fixture")
        .join(scenario);
    let path = root.join("migrations/001.sql");
    let sql = std::fs::read_to_string(&path).unwrap();
    let mut facts = extract_migration_facts(&sql);
    facts.set_path(path);
    (root, facts)
}

#[test]
fn reports_unindexed_foreign_keys_and_honors_indexes_directives_and_allowlists() {
    let (root, facts) = load_scenario("fail");
    let findings = fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &Options::default(),
        false,
        &HistoryCache::default(),
    );
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, fk_index::RULE_ID);
    assert_eq!(findings[0].target.as_deref(), Some("comments.post_id"));

    let (root, facts) = load_scenario("pass");
    assert!(fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &Options::default(),
        false,
        &HistoryCache::default()
    )
    .is_empty());

    let (root, facts) = load_scenario("directive");
    assert!(fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &Options::default(),
        false,
        &HistoryCache::default()
    )
    .is_empty());

    let (root, facts) = load_scenario("allow");
    let opts = Options {
        allowed_columns: BTreeMap::from([
            ("comments.post_id".to_string(), 0),
            ("comments.stale_id".to_string(), 1),
        ]),
        ..Options::default()
    };
    let findings = fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &opts,
        true,
        &HistoryCache::default(),
    );
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert!(
        findings[0]
            .message
            .contains("stale postgres-fk-index allowedColumns entry: comments.stale_id"),
        "{findings:#?}"
    );
}

#[test]
fn empty_fk_columns_are_skipped() {
    let (root, mut facts) = load_scenario("fail");
    facts.foreign_keys[0].column_names.clear();
    if let Some(ddl) = &mut facts.ddl_projection {
        ddl.foreign_keys[0].column_names.clear();
    }
    let findings = fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &Options::default(),
        false,
        &HistoryCache::default(),
    );
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn directive_on_line_rejects_empty_or_zero_line_inputs() {
    assert!(!fk_index::directive_on_line("", 0, "fk-index-allow"));
    assert!(!fk_index::directive_on_line("post_id uuid", 1, ""));
}

#[test]
fn missing_overlay_source_is_unanalyzable() {
    let root = std::env::temp_dir().join("nm-3387-fk-absent");
    let path = root.join("migrations").join("001.sql");
    let facts = SqlSchemaFileFacts {
        path,
        ..Default::default()
    };
    let findings = fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &Options::default(),
        false,
        &HistoryCache::default(),
    );
    assert!(
        findings.iter().any(|finding| {
            finding.target.as_deref() == Some("unanalyzable")
                && finding.message.contains("cannot read source")
        }),
        "{findings:?}"
    );
}

#[test]
fn only_executed_column_constraints_cover_foreign_keys() {
    let (root, facts) = load_scenario("conditional-column");
    let findings = fk_index::evaluate(
        &root,
        &[&facts],
        &FsSources,
        &Options::default(),
        false,
        &HistoryCache::default(),
    );
    let targets: Vec<_> = findings.iter().map(|f| f.target.as_deref()).collect();
    assert_eq!(targets, [Some("b.a_id"), Some("c.a_id")], "{findings:#?}");
}

#[test]
fn skipped_additions_leave_existing_columns_and_sibling_constraints_intact() {
    let (_, facts) = load_scenario("skipped-inline-fk");
    let state = no_mistakes_postgres_sql::SchemaState::from_migration_files(&[&facts]);
    let child = state.relation("public", "child").unwrap();
    assert!(child.indexes.is_empty());
    assert!(child.check_constraints.is_empty());
    assert!(child
        .columns
        .iter()
        .all(|column| column.default_expression.is_none()));
    assert_eq!(child.foreign_keys.len(), 3);
    assert!(child.foreign_keys.contains_key("actual"));
}
