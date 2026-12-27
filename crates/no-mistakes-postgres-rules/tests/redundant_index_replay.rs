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
    assert!(run(RunnerSession::Shared).is_empty());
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
