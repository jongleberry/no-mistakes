use super::*;

#[test]
fn identical_indexes_count_surviving_primary_keys() {
    let (root, facts) = load_scenario_dir("identical");
    let refs: Vec<_> = facts.iter().collect();
    let found = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    assert!(found
        .iter()
        .any(|f| f.target.as_deref() == Some("orders.orders_id_plain")));
}

#[test]
fn identical_indexes_follow_constraint_origins_and_search_paths() {
    let (root, facts) = load_scenario_dir("identical-replay");
    let refs: Vec<_> = facts.iter().collect();
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &Options::default(), false);
    let expected = [
        r#"quoted."userId_idx""#,
        "table_u.table_u_copy",
        "table_p.table_p_copy",
        "column_u.column_u_copy",
        "column_p.column_p_copy",
        "split.split_id",
        "split.split_slug",
        "split.split_code",
        "split.split_num",
        "guarded.guarded_id",
        "altered.altered_id",
        "changed.changed_id",
        "backwards.backwards_id",
        "scoped.scoped_id",
        "scoped.scoped_b",
        "public.dumped.dumped_id",
        "public.dumped.dumped_b",
    ];
    assert_eq!(findings.len(), expected.len(), "{findings:#?}");
    for target in expected {
        assert!(
            findings.iter().any(|f| f.target.as_deref() == Some(target)),
            "{target}: {findings:#?}"
        );
    }
}

#[test]
fn identical_indexes_match_only_their_replayed_schema() {
    let (root, facts) = load_scenario_dir("identical-schemas");
    let refs: Vec<_> = facts.iter().collect();
    for default_schema in ["public", "app"] {
        let opts = Options {
            default_schema: default_schema.into(),
            ..Options::default()
        };
        let findings = redundant_index::evaluate(&root, &refs, &FsSources, &opts, false);
        let tenant_lines: BTreeSet<_> = findings
            .iter()
            .filter(|f| f.file.ends_with("003.sql"))
            .map(|f| f.line)
            .collect();
        assert_eq!(
            tenant_lines,
            BTreeSet::from([3, 5, 7, 11, 13]),
            "{findings:#?}"
        );
        let targets: BTreeSet<_> = findings
            .iter()
            .filter_map(|f| f.target.as_deref())
            .collect();
        assert_eq!(
            targets,
            BTreeSet::from([
                "ordinary.ordinary_id",
                "ordinary.ordinary_b",
                "t.t_id",
                "t.t_b",
                "recovered.recovered_id",
                "tenant_orders.by_id",
                "tenant_orders.by_ref_b",
                "tenant_orders.by_code_b",
                "carried.carried_id",
                "carried.carried_ref_b",
            ]),
            "{default_schema}: {findings:#?}"
        );
    }
}

#[test]
fn identical_indexes_reset_the_path_for_a_new_connection() {
    let (root, facts) = load_scenario_dir("identical-schemas");
    let refs: Vec<_> = facts.iter().collect();
    let opts = Options {
        migration_runner: redundant_index::MigrationRunner {
            session: redundant_index::RunnerSession::PerFile,
            ..Default::default()
        },
        ..Options::default()
    };
    let findings = redundant_index::evaluate(&root, &refs, &FsSources, &opts, false);
    assert!(findings.iter().any(|f| f.file.ends_with("003.sql")));
    assert!(
        !findings.iter().any(|f| f.file.ends_with("004.sql")),
        "{findings:#?}"
    );
}

fn runner_targets(
    scenario: &str,
    session: redundant_index::RunnerSession,
    transaction: redundant_index::RunnerTransaction,
) -> BTreeSet<String> {
    let (root, facts) = load_scenario_dir(scenario);
    let refs: Vec<_> = facts.iter().collect();
    let opts = Options {
        migration_runner: redundant_index::MigrationRunner {
            session,
            transaction,
        },
        detect_repeated_definitions: true,
        ..Options::default()
    };
    redundant_index::evaluate(&root, &refs, &FsSources, &opts, false)
        .into_iter()
        .filter_map(|f| f.target)
        .collect()
}

#[test]
fn identical_indexes_respect_per_file_local_paths_and_early_transaction_ends() {
    use redundant_index::{RunnerSession::Shared, RunnerTransaction::PerFile};
    let targets = runner_targets("identical-local", Shared, PerFile);
    assert_eq!(
        targets,
        BTreeSet::from([
            "in_app.in_app_id".into(),
            "in_app.in_app_b".into(),
            "items.items_c".into(),
            "items.items_d".into(),
            "items.items_e".into(),
        ])
    );
}

#[test]
fn identical_indexes_share_explicit_transactions_and_restore_rolled_back_drops() {
    use redundant_index::{RunnerSession::Shared, RunnerTransaction};
    let targets = runner_targets("identical-transactions", Shared, RunnerTransaction::None);
    assert_eq!(
        targets,
        BTreeSet::from([
            "items.items_b".into(),
            "items.items_id".into(),
            "items.items_d".into(),
        ])
    );
}

#[test]
fn identical_indexes_preserve_unknown_paths_until_the_session_ends() {
    use redundant_index::{RunnerSession, RunnerTransaction};
    let run = |session| runner_targets("identical-unknown", session, RunnerTransaction::None);
    assert_eq!(
        run(RunnerSession::Shared),
        BTreeSet::from(["unanalyzable".into()])
    );
    assert_eq!(
        run(RunnerSession::PerFile),
        BTreeSet::from(["items.second".into()])
    );
}

#[test]
fn identical_indexes_roll_back_open_work_at_disconnect() {
    use redundant_index::{RunnerSession::PerFile, RunnerTransaction};
    let targets = runner_targets("identical-transactions", PerFile, RunnerTransaction::None);
    assert_eq!(
        targets,
        BTreeSet::from([
            "items.items_b".into(),
            "items.items_c".into(),
            "items.items_d".into(),
        ])
    );
}

#[test]
fn identical_indexes_survive_repeated_definition_resets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-redundant-index/fixture/identical-barriers");
    let parse = |name: &str| {
        let path = root.join(name);
        let mut facts = extract_migration_facts(&std::fs::read_to_string(&path).unwrap());
        facts.set_path(path);
        facts
    };
    let first = parse("001.sql");
    let proven = Some("public.items.items_b");
    let uncertain = Some("unanalyzable");
    for (file, expected) in [("combined.sql", proven), ("before.sql", uncertain)] {
        let found = redundant_index::evaluate(
            &root,
            &[&parse(file)],
            &FsSources,
            &Options::default(),
            false,
        );
        assert_eq!(found.len(), 1, "{file}: {found:#?}");
        assert_eq!(found[0].target.as_deref(), expected, "{file}: {found:#?}");
    }
    for (after, expected) in [
        ("drop-view.sql", proven),
        ("drop-type.sql", proven),
        ("publication.sql", proven),
        ("rename-index.sql", uncertain),
        ("alter-index.sql", uncertain),
        ("drop-schema.sql", uncertain),
        ("simple-do.sql", uncertain),
        ("do.sql", uncertain),
        ("call.sql", uncertain),
        ("drop-index.sql", None),
        ("drop-items.sql", None),
    ] {
        let tail = parse(after);
        let found = redundant_index::evaluate(
            &root,
            &[&first, &tail],
            &FsSources,
            &Options::default(),
            false,
        );
        assert_eq!(
            found.len(),
            usize::from(expected.is_some()),
            "{after}: {found:#?}"
        );
        if let Some(f) = found.first() {
            assert_eq!(f.target.as_deref(), expected, "{after}: {found:#?}");
            assert_eq!(f.message.contains("drop it"), expected == proven);
        }
    }
}

#[test]
fn only_executed_column_constraints_cover_equal_keys() {
    use redundant_index::{RunnerSession::Shared, RunnerTransaction::PerFile};
    assert_eq!(
        runner_targets("conditional-column", Shared, PerFile),
        BTreeSet::from(["things.code_plain".into(), "things.id_plain".into()])
    );
}

#[test]
fn wider_index_does_not_make_an_attached_partition_index_droppable() {
    use redundant_index::{RunnerSession::Shared, RunnerTransaction::PerFile};
    assert!(runner_targets("attached-prefix", Shared, PerFile).is_empty());
}

#[test]
fn pair_decisions_agree_with_replayed_catalog_in_both_orders() {
    use no_mistakes_postgres_engine::SchemaCatalog;
    use no_mistakes_postgres_sql::SchemaState;
    use redundant_index::catalog;
    for scenario in ["pairs-forward", "pairs-reverse"] {
        let (root, facts) = load_scenario_dir(scenario);
        let refs: Vec<_> = facts.iter().collect();
        let opts = Options::default();
        let sql = redundant_index::evaluate(&root, &refs, &FsSources, &opts, false);
        let state = SchemaState::from_migration_files(&refs);
        let schema = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
        let diagnostics = catalog::scan(&schema, true).unwrap();
        let snapshot = catalog::findings("schema.json", &diagnostics, &opts);
        for found in [sql, snapshot] {
            let mut targets: Vec<_> = found.iter().map(|f| f.target.as_deref().unwrap()).collect();
            targets.sort_unstable();
            assert_eq!(
                targets,
                [
                    "descending.descending_z",
                    r#"dotted."z.dot""#,
                    "included.included_a",
                    r#"mixed."userId_idx""#,
                    "nulls.nulls_z",
                    "partial.partial_z",
                    "payload.payload_z",
                    "pk_payload.pk_payload_a",
                    "pkey.pkey_a",
                    "plain.plain_z",
                    "unanalyzable",
                    "unanalyzable",
                    "uniq.uniq_a"
                ],
                "{scenario}: {found:#?}"
            );
        }
    }
}

#[test]
fn expression_ordering_agrees_with_replayed_catalog() {
    use no_mistakes_postgres_engine::SchemaCatalog;
    use no_mistakes_postgres_sql::SchemaState;
    use redundant_index::catalog;
    let (root, facts) = load_scenario_dir("expression-ordering");
    let refs: Vec<_> = facts.iter().collect();
    let opts = Options::default();
    let sql = redundant_index::evaluate(&root, &refs, &FsSources, &opts, false);
    let state = SchemaState::from_migration_files(&refs);
    let schema = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    let diagnostics = catalog::scan(&schema, true).unwrap();
    let snapshot = catalog::findings("schema.json", &diagnostics, &opts);
    for found in [sql, snapshot] {
        assert_eq!(found.len(), 3, "{found:#?}");
        for name in [
            "matching.matching_a",
            "matching.matching_z",
            "backward.backward_z",
        ] {
            assert!(
                found
                    .iter()
                    .any(|finding| finding.target.as_deref() == Some("unanalyzable")
                        && finding.message.starts_with(name)),
                "{found:#?}"
            );
        }
    }
}
