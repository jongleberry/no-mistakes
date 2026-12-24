use super::super::{ConflictSeverity, ConflictTreatment, Reports, Scope};
use super::static_evidence::{for_queries, scoped_projection};
use super::{project, ProjectInput};
use crate::test_support::FsSources;
use crate::SchemaState;
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf()
}

fn repo_join(root: &Path, rel: &str) -> PathBuf {
    RepoPath::parse(rel).unwrap().to_os_path(root)
}

fn supplement_root() -> PathBuf {
    repo_join(
        &repo_root(),
        "test-cases/codebase-analysis/postgres-catalog-supplement/fixture",
    )
}

#[test]
fn saved_live_payload_prefers_database_conflicts_and_rejects_wrong_scope() {
    let root = supplement_root();
    let catalog_path = repo_join(&root, "catalog.json");
    let prepared_payload =
        serde_json::from_str(&std::fs::read_to_string(catalog_path).unwrap()).unwrap();
    let file = "01_accounts.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(repo_join(&root, file)).unwrap());
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let scope = Scope {
        escaped_roots: vec![],
        shape: false,
        migrations: vec![file.into()],
        path: "old.json".into(),
    };
    let input = ProjectInput {
        root: &root,
        sources: &FsSources,
        schema: Some("public"),
        live: Some(&prepared_payload),
        treatment: ConflictTreatment::Database,
        severity: ConflictSeverity::Warn,
        collect_gaps: false,
    };
    let mut reports = Reports::default();
    let projection = project(&state, &scope, input, &mut reports)
        .unwrap()
        .unwrap();
    assert!(projection.alternate.is_none());
    let accounts = projection.source.table("accounts").unwrap();
    assert_eq!(accounts.columns[1].name, "dbName");
    assert_eq!(reports.warnings.len(), 2);

    let mismatch = project(
        &state,
        &scope,
        ProjectInput {
            schema: Some("audit"),
            ..input
        },
        &mut Reports::default(),
    );
    assert!(mismatch.err().unwrap().to_string().contains("incompatible"));
}

#[test]
fn strict_gap_collection_resolves_through_every_catalog_treatment() {
    let root = supplement_root();
    let catalog_path = repo_join(&root, "catalog.json");
    let payload: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(catalog_path).unwrap()).unwrap();
    let file = "01_accounts.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(repo_join(&root, file)).unwrap());
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let incomplete: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo_join(&root, "incomplete-columns.json")).unwrap(),
    )
    .unwrap();
    for treatment in [
        ConflictTreatment::Sql,
        ConflictTreatment::Both,
        ConflictTreatment::Database,
        ConflictTreatment::Skip,
    ] {
        let input = ProjectInput {
            root: &root,
            sources: &FsSources,
            schema: Some("public"),
            live: Some(&payload),
            treatment,
            severity: ConflictSeverity::Warn,
            collect_gaps: true,
        };
        for shape in [false, true] {
            let scope = Scope {
                escaped_roots: vec![],
                shape,
                migrations: vec![file.into()],
                path: "old.json".into(),
            };
            let projection = project(&state, &scope, input, &mut Reports::default())
                .unwrap()
                .unwrap();
            assert!(
                projection.unresolved.is_empty(),
                "{treatment:?} shape={shape}: the complete catalog resolves every replay gap"
            );
            let gapped = project(
                &state,
                &scope,
                ProjectInput {
                    live: Some(&incomplete),
                    ..input
                },
                &mut Reports::default(),
            )
            .unwrap()
            .unwrap();
            let expect_gaps = treatment != ConflictTreatment::Skip;
            assert_eq!(
                !gapped.unresolved.is_empty(),
                expect_gaps,
                "{treatment:?} shape={shape}: incomplete catalog gap presence"
            );
        }
    }
}

#[test]
fn the_default_live_observation_keeps_replay_facts_from_other_schemas() {
    let root = repo_join(&repo_root(), "fixtures/postgres/schema-supplement");
    let catalog = repo_join(&root, "review-scope.json");
    let observed = serde_json::from_reader(std::fs::File::open(catalog).unwrap()).unwrap();
    let file = "review-scope.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(repo_join(&root, file)).unwrap());
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let input = ProjectInput {
        root: &root,
        sources: &FsSources,
        schema: None,
        live: Some(&observed),
        treatment: ConflictTreatment::Skip,
        severity: ConflictSeverity::Warn,
        collect_gaps: false,
    };
    let scope = Scope {
        escaped_roots: vec![],
        shape: false,
        migrations: vec![file.into()],
        path: String::new(),
    };
    let result = project(&state, &scope, input, &mut Reports::default())
        .unwrap()
        .unwrap();
    assert!(result.source.relation("public.entries").is_some());
    assert!(result.source.relation("audit.entries").is_some());
}

#[test]
fn scoped_projection_retains_proven_tables_after_a_cross_schema_parent_change() {
    let fixture = repo_join(
        &repo_root(),
        "test-cases/codebase-analysis/postgres-idempotent-guards/fixture/review-cross-schema.sql",
    );
    let sql = std::fs::read_to_string(fixture).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let evidence = for_queries(&state, Some("public"));
    assert!(!evidence.query_schema_complete);
    let (catalog, evidence) = scoped_projection(&state, Some("public"), evidence)
        .unwrap()
        .unwrap();
    assert!(evidence.query_schema_complete);
    assert!(catalog.resolves_to_skipped_table("public.child"));
    assert!(catalog.resolves_to_skipped_table("public.required"));
    assert_eq!(
        catalog.unique_keys("public.readers"),
        [vec![String::from("id")]]
    );
}
