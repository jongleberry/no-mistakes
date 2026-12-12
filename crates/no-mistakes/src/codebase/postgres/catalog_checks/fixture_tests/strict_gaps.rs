use super::*;
use no_mistakes_invocation::RepoPath;

fn repo_join(root: &Path, rel: &str) -> PathBuf {
    RepoPath::parse(rel).unwrap().to_os_path(root)
}

#[test]
fn strict_gap_collection_resolves_through_every_catalog_treatment() {
    let root = root();
    let catalog_path = repo_join(&root, "catalog.json");
    let sources = source_store_for_files(std::slice::from_ref(&catalog_path));
    let payload: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(catalog_path).unwrap()).unwrap();
    let file = "01_accounts.sql";
    let facts = no_mistakes_postgres_sql::extract_migration_facts(
        &std::fs::read_to_string(repo_join(&root, file)).unwrap(),
    );
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let incomplete: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(repo_join(&root, "incomplete-columns.json")).unwrap(),
    )
    .unwrap();
    for treatment in [
        CatalogConflictTreatment::Sql,
        CatalogConflictTreatment::Both,
        CatalogConflictTreatment::Database,
        CatalogConflictTreatment::Skip,
    ] {
        let input = ProjectInput {
            root: &root,
            sources: &sources,
            schema: Some("public"),
            live: Some(&payload),
            treatment,
            severity: CatalogConflicts::Warn,
            collect_gaps: true,
        };
        for shape in [false, true] {
            let scope = Scope {
                shape,
                migrations: vec![file.into()],
                path: "old.json".into(),
            };
            let projection = project::project(&state, &scope, input, &mut Reports::default())
                .unwrap()
                .unwrap();
            assert!(
                projection.unresolved.is_empty(),
                "{treatment:?} shape={shape}: the complete catalog resolves every replay gap"
            );
            let gapped = project::project(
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
            // Skip trusts the catalog without comparing it against migration
            // evidence, so a catalog declaring complete coverage resolves the
            // gaps the conflict-aware treatments keep.
            let expect_gaps = treatment != CatalogConflictTreatment::Skip;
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
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let root = repo_join(&repo, "fixtures/postgres/schema-supplement");
    let catalog = repo_join(&root, "review-scope.json");
    let sources = source_store_for_files(std::slice::from_ref(&catalog));
    let observed = serde_json::from_reader(std::fs::File::open(catalog).unwrap()).unwrap();
    let file = "review-scope.sql";
    let facts = no_mistakes_postgres_sql::extract_migration_facts(
        &std::fs::read_to_string(repo_join(&root, file)).unwrap(),
    );
    let state = SchemaState::from_named_files(&[(file, &facts)]);
    let input = ProjectInput {
        root: &root,
        sources: &sources,
        schema: None,
        live: Some(&observed),
        treatment: CatalogConflictTreatment::Skip,
        severity: CatalogConflicts::Warn,
        collect_gaps: false,
    };
    let scope = Scope {
        shape: false,
        migrations: vec![file.into()],
        path: String::new(),
    };
    let result = project::project(&state, &scope, input, &mut Reports::default())
        .unwrap()
        .unwrap();
    assert!(result.source.relation("public.entries").is_some());
    assert!(result.source.relation("audit.entries").is_some());
}
