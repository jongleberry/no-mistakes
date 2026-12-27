use no_mistakes_postgres_rules::redundant_index::{self, redundancy, scan, Options};
use no_mistakes_postgres_sql::migration_order::cmp_sql_rel;
use no_mistakes_postgres_sql::{
    extract_migration_facts, SqlCreateIndexMetadata, SqlIndexParam, SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::cmp::Ordering;
use std::collections::BTreeSet;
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

fn param(name: &str, ordering: Option<&str>, nulls: Option<&str>) -> SqlIndexParam {
    SqlIndexParam {
        name: Some(name.to_string()),
        expression: name.to_string(),
        ordering: ordering.map(str::to_string),
        nulls_ordering: nulls.map(str::to_string),
        ..Default::default()
    }
}

fn idx(name: &str, columns: Vec<SqlIndexParam>) -> SqlCreateIndexMetadata {
    SqlCreateIndexMetadata {
        table_name: "events".to_string(),
        name: Some(name.to_string()),
        leading_column: columns.first().and_then(|column| column.name.clone()),
        columns,
        ..Default::default()
    }
}

fn live(index: &SqlCreateIndexMetadata) -> redundancy::LiveIndex<'_> {
    redundancy::LiveIndex {
        rel: "migrations/001.sql".to_string(),
        path: Path::new("migrations/001.sql"),
        index,
    }
}

fn load_scenario_dir(scenario: &str) -> (PathBuf, Vec<SqlSchemaFileFacts>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture")
        .join(scenario);
    let mut paths: Vec<PathBuf> = std::fs::read_dir(root.join("migrations"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("sql"))
        .collect();
    paths.sort();
    let facts = paths
        .into_iter()
        .map(|path| {
            let sql = std::fs::read_to_string(&path).unwrap();
            let mut facts = extract_migration_facts(&sql);
            facts.set_path(path);
            facts
        })
        .collect();
    (root, facts)
}

#[test]
fn evaluates_saved_prefix_dropped_case_variant_and_repeated_definition_fixtures() {
    let (root, facts) = load_scenario_dir("fail");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, redundant_index::RULE_ID);
    assert_eq!(
        findings[0].target.as_deref(),
        Some("events.idx_events__topic_id")
    );

    let (root, facts) = load_scenario_dir("dropped");
    let refs: Vec<_> = facts.iter().collect();
    assert!(
        redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false).is_empty()
    );

    let (root, facts) = load_scenario_dir("case-variant-tables");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(
        findings[0].target.as_deref(),
        Some(r#""Events".idx_a"#),
        "{findings:#?}"
    );

    let (root, facts) = load_scenario_dir("repeated-definitions");
    let refs: Vec<_> = facts.iter().collect();
    let opts = Options::new("", std::iter::empty::<String>(), true);
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &opts, false);
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("repeated-migration-definition")),
        "{findings:#?}"
    );
}

#[test]
fn prefix_helpers_cover_predicate_include_and_sort() {
    let short = idx("short", vec![param("topic_id", None, None)]);
    let long = idx(
        "long",
        vec![
            param("topic_id", None, None),
            param("created_at", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(&live(&short), &live(&long)));
    let unique = SqlCreateIndexMetadata {
        unique: true,
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&unique),
        &live(&long)
    ));
    let other_pred = SqlCreateIndexMetadata {
        predicate_key: Some("deleted_at is null".to_string()),
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&other_pred),
        &live(&long)
    ));
    let include_short = SqlCreateIndexMetadata {
        include_columns: vec!["status".to_string()],
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&include_short),
        &live(&long)
    ));
    let include_long = SqlCreateIndexMetadata {
        include_columns: vec!["status".to_string()],
        ..long.clone()
    };
    assert!(redundancy::is_redundant_prefix(
        &live(&include_short),
        &live(&include_long)
    ));
    let desc = idx(
        "desc",
        vec![param("created_at", Some("desc"), Some("last"))],
    );
    let desc_long = idx(
        "desc_long",
        vec![
            param("created_at", Some("desc"), None),
            param("topic_id", None, None),
        ],
    );
    assert!(!redundancy::is_redundant_prefix(
        &live(&desc),
        &live(&desc_long)
    ));
    let desc_match = idx(
        "desc_match",
        vec![
            param("created_at", Some("desc"), Some("last")),
            param("topic_id", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(
        &live(&desc),
        &live(&desc_match)
    ));
    let gin = SqlCreateIndexMetadata {
        access_method: "gin".to_string(),
        ..short.clone()
    };
    assert!(!redundancy::is_redundant_prefix(&live(&gin), &live(&long)));
    let unnamed = SqlCreateIndexMetadata {
        name: None,
        ..short.clone()
    };
    assert!(redundancy::is_redundant_prefix(
        &live(&unnamed),
        &live(&long)
    ));
    let empty = idx("empty", Vec::new());
    assert!(!redundancy::is_redundant_prefix(
        &live(&empty),
        &live(&long)
    ));
}

#[test]
fn folded_table_column_schema_and_drop_names_follow_postgres_naming() {
    // The issue #9069 fixture: "Kept" and Kept are different tables (no finding),
    // while Folded and folded are one table (folded_a is redundant).
    let (root, facts) = load_scenario_dir("folded-table-names");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(
        findings[0].target.as_deref(),
        Some("folded.folded_a"),
        "{findings:#?}"
    );
    assert!(findings[0].file.ends_with("2_folded.sql"), "{findings:#?}");

    // Unquoted column and include names fold: (A) is a prefix of (a, b), and
    // INCLUDE (B) is subsumed by INCLUDE (b), also behind a UNIQUE constraint. A
    // quoted "A" is another column, on either side.
    let (root, facts) = load_scenario_dir("folded-column-names");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    let targets: BTreeSet<_> = findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        BTreeSet::from([
            "cols.col_folded_a",
            "inc_cols.col_include_folded",
            "uniq_cols.uniq_folded_a",
        ]),
        "{findings:#?}"
    );

    // The schema part folds the same way: App.things is app.things, "App".things is
    // not, and neither is things, whose schema is not known.
    let (root, facts) = load_scenario_dir("folded-schema-names");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(
        findings[0].target.as_deref(),
        Some("app.things.schema_folded_a"),
        "{findings:#?}"
    );

    // DROP INDEX and DROP TABLE fold the same way, so no redundant pair is left.
    let (root, facts) = load_scenario_dir("folded-drop-names");
    let refs: Vec<_> = facts.iter().collect();
    assert!(
        redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false).is_empty()
    );
}

#[test]
fn directive_on_line_ignores_empty_or_missing_lines() {
    assert!(!scan::directive_on_line("", 0, "redundant-index-allow"));
    assert!(!scan::directive_on_line("CREATE INDEX idx ON t (a)", 1, ""));
    assert!(scan::directive_on_line(
        "CREATE INDEX idx ON t (a); -- skip-index",
        1,
        "skip-index"
    ));
}

#[test]
fn different_tables_are_not_redundant() {
    let short = idx("short", vec![param("topic_id", None, None)]);
    let other = SqlCreateIndexMetadata {
        table_name: "other".to_string(),
        columns: vec![
            param("topic_id", None, None),
            param("created_at", None, None),
        ],
        ..idx("long", vec![param("topic_id", None, None)])
    };
    assert!(!redundancy::is_redundant_prefix(
        &live(&short),
        &live(&other)
    ));
}

#[test]
fn omitted_btree_sort_options_match_asc_nulls_last() {
    let short = idx("short", vec![param("topic_id", None, None)]);
    let long = idx(
        "long",
        vec![
            param("topic_id", Some("asc"), Some("last")),
            param("created_at", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(&live(&short), &live(&long)));
    let first = idx("first", vec![param("topic_id", Some("asc"), Some("first"))]);
    assert!(!redundancy::is_redundant_prefix(
        &live(&first),
        &live(&long)
    ));
}

#[test]
fn omitted_desc_nulls_default_to_first_not_last() {
    let omitted = idx("omitted", vec![param("created_at", Some("desc"), None)]);
    let last = idx(
        "last",
        vec![
            param("created_at", Some("desc"), Some("last")),
            param("topic_id", None, None),
        ],
    );
    assert!(!redundancy::is_redundant_prefix(
        &live(&omitted),
        &live(&last)
    ));
    let first = idx(
        "first",
        vec![
            param("created_at", Some("desc"), Some("first")),
            param("topic_id", None, None),
        ],
    );
    assert!(redundancy::is_redundant_prefix(
        &live(&omitted),
        &live(&first)
    ));
}

#[test]
fn numeric_filename_prefixes_sort_before_lexicographic_digits() {
    assert_eq!(cmp_sql_rel("2.sql", "10.sql"), Ordering::Less);
    assert_eq!(
        cmp_sql_rel("migrations/V2__create.sql", "migrations/V10__drop.sql"),
        Ordering::Less
    );
    assert_eq!(
        cmp_sql_rel("migrations/2.sql", "other/10.sql"),
        Ordering::Less
    );
    assert_eq!(
        cmp_sql_rel("migrations/notes.sql", "migrations/schema.sql"),
        "migrations/notes.sql".cmp("migrations/schema.sql")
    );
    let overflow = format!("migrations/{}.sql", "9".repeat(40));
    assert_eq!(
        cmp_sql_rel(&overflow, "migrations/1.sql"),
        overflow.as_str().cmp("migrations/1.sql")
    );
}

#[test]
fn describe_index_falls_back_to_columns_for_unnamed_indexes() {
    let unnamed = SqlCreateIndexMetadata {
        name: None,
        columns: vec![
            param("topic_id", None, None),
            SqlIndexParam {
                name: None,
                ..Default::default()
            },
        ],
        ..idx("unused", vec![param("topic_id", None, None)])
    };
    let described = redundancy::describe_index(&unnamed);
    assert!(described.contains("implicit index"));
    assert!(described.contains("<expr>"));
}

#[test]
fn missing_overlay_source_is_unanalyzable() {
    let root = std::env::temp_dir().join("nm-3387-redundant-absent");
    let path = root.join("migrations").join("001.sql");
    let shorter = idx("idx_events__topic_id", vec![param("topic_id", None, None)]);
    let mut longer = idx(
        "idx_events__topic_id__created_at",
        vec![
            param("topic_id", None, None),
            param("created_at", None, None),
        ],
    );
    longer.line = 2;
    longer.source_order = 1;
    let facts = SqlSchemaFileFacts {
        path,
        indexes: vec![shorter, longer],
        ..Default::default()
    };
    let findings =
        redundant_index::evaluate(&root, &[&facts], &FsSources, &Options::default(), false);
    assert!(
        findings.iter().any(|finding| {
            finding.target.as_deref() == Some("unanalyzable")
                && finding.message.contains("cannot read source")
        }),
        "{findings:?}"
    );
}

#[test]
fn opaque_function_rollback_restores_search_path_while_call_and_commit_suspend() {
    let eval = |files: &[(&str, &str)]| {
        let root = Path::new("/virtual");
        let parsed: Vec<_> = files
            .iter()
            .map(|(name, sql)| {
                let mut facts = extract_migration_facts(sql);
                facts.set_path(root.join("migrations").join(name));
                facts
            })
            .collect();
        let refs: Vec<_> = parsed.iter().collect();
        let opts = Options::new("", std::iter::empty::<String>(), true);
        redundant_index::evaluate(root, &refs, &FsSources, &opts, false)
            .into_iter()
            .filter(|finding| finding.target.as_deref() == Some("repeated-migration-definition"))
            .collect::<Vec<_>>()
    };

    let rollback_fn = eval(&[
        (
            "0001.sql",
            "CREATE TABLE public.items (id int); CREATE INDEX items_idx ON public.items (id);",
        ),
        ("0002.sql", "BEGIN; SELECT public.backfill(); ROLLBACK;"),
        (
            "0003.sql",
            "CREATE INDEX IF NOT EXISTS items_idx ON public.items (id);",
        ),
    ]);
    assert_eq!(rollback_fn.len(), 1, "{rollback_fn:#?}");

    let commit_fn = eval(&[
        (
            "0001.sql",
            "CREATE TABLE public.items (id int); CREATE INDEX items_idx ON public.items (id);",
        ),
        ("0002.sql", "BEGIN; SELECT public.backfill(); COMMIT;"),
        (
            "0003.sql",
            "CREATE INDEX IF NOT EXISTS items_idx ON public.items (id);",
        ),
    ]);
    assert!(commit_fn.is_empty(), "{commit_fn:#?}");

    let rollback_call = eval(&[
        (
            "0001.sql",
            "CREATE TABLE public.items (id int); CREATE INDEX items_idx ON public.items (id);",
        ),
        ("0002.sql", "BEGIN; CALL public.backfill(); ROLLBACK;"),
        (
            "0003.sql",
            "CREATE INDEX IF NOT EXISTS items_idx ON public.items (id);",
        ),
    ]);
    assert!(rollback_call.is_empty(), "{rollback_call:#?}");

    let cascade_drop = eval(&[
        ("0001.sql", "CREATE TABLE public.parent (id int); CREATE TABLE public.child (id int); CREATE INDEX child_idx ON public.child (id);"),
        ("0002.sql", "CREATE TEMP TABLE child (id int) INHERITS (parent); DROP TABLE parent CASCADE;"),
        ("0003.sql", "DROP TABLE child; CREATE INDEX child_idx ON public.child (id);"),
    ]);
    assert!(cascade_drop.is_empty(), "{cascade_drop:#?}");
}

#[test]
fn identical_indexes_keep_a_stable_cover_and_protect_uniqueness() {
    let (root, facts) = load_scenario_dir("identical-controls");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert_eq!(findings.len(), 4, "{findings:#?}");
    for (target, cover) in [
        ("child.child_a", "child_z"),
        ("events.events_z", "events_a"),
        ("events.events_b", "events_a"),
        ("events.events_plain", "events_unique"),
    ] {
        assert!(
            findings
                .iter()
                .any(|f| f.target.as_deref() == Some(target) && f.message.contains(cover)),
            "{findings:#?}"
        );
    }
}

#[test]
fn identical_indexes_count_surviving_primary_keys() {
    let (root, facts) = load_scenario_dir("identical");
    let refs: Vec<_> = facts.iter().collect();
    let found = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert!(found
        .iter()
        .any(|f| f.target.as_deref() == Some("orders.orders_id_plain")));
}
