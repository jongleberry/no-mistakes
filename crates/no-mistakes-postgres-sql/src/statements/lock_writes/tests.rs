use super::collect;

fn fixture(name: &str) -> String {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/statements")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn statements(name: &str) -> Vec<sqlparser::ast::Statement> {
    crate::parse::parse_postgres_sql(&fixture(name)).unwrap()
}

fn statement_checks(name: &str) -> Vec<Vec<super::StatementLockCheck>> {
    let sql = fixture(name);
    let prepared = crate::parse::PreparedSql::new(&sql);
    prepared
        .parse()
        .unwrap()
        .iter()
        .map(|statement| {
            collect::<true>(
                std::slice::from_ref(statement),
                None,
                false,
                None,
                prepared.tokens(),
            )
            .statement_checks
        })
        .collect()
}

#[test]
fn lock_write_lifecycle_records_executed_targets_and_invalidates_join_keys() {
    let statements = statements("lock-write-lifecycle.sql");
    let legacy = collect::<false>(&statements, None, false, None, &[]);
    let advanced = collect::<true>(&statements, None, false, None, &[]);
    let mut shared = advanced.clone();
    assert_eq!(
        std::mem::take(&mut shared.ddl_events),
        [super::DdlEvent::Lock(0), super::DdlEvent::Lock(1)]
    );
    assert_eq!(legacy, shared);
    assert!(advanced.relation_identity_changed);
    assert!(advanced.transaction_boundary);
    assert_eq!(
        advanced.table_locks,
        [Some("accounts".into()), Some("sources".into())]
    );
    assert_eq!(advanced.writes.len(), 4);
    for row in &advanced.writes {
        assert_eq!(row.relation.as_deref(), Some("accounts"));
        assert!(row.has_predicate);
    }
    for index in [0, 2] {
        assert_eq!(advanced.writes[index].key, Some(("id".into(), "$1".into())));
    }
    for index in [1, 3] {
        assert_eq!(advanced.writes[index].key, None);
    }
}

#[test]
fn cte_lock_scopes_do_not_leak_into_following_statements() {
    let statements = statements("lock-cte-scopes.sql");
    for facts in [
        collect::<false>(&statements, None, false, None, &[]),
        collect::<true>(&statements, None, false, None, &[]),
    ] {
        assert_eq!(facts.locks.len(), 2);
        assert_eq!(facts.locks[0].relation, None);
        assert_eq!(facts.locks[1].relation.as_deref(), Some("accounts"));
        assert_eq!(facts.locks[1].key, Some(("id".into(), "$1".into())));
        assert!(!facts.transaction_boundary);
        assert!(!facts.relation_identity_changed);
    }
}

#[test]
fn has_executed_lock_skips_prepared_unused_ctes_and_zero_limits() {
    let expected = [
        true, true, true, true, false, false, false, false, false, true, true, false, false, false,
        true, false, true, true, true, true,
    ];
    let sql = fixture("executed-locks.sql");
    let prepared = crate::parse::PreparedSql::new(&sql);
    let parsed = prepared.parse().unwrap();
    assert_eq!(parsed.len(), expected.len());
    for (index, statement) in parsed.iter().enumerate() {
        let legacy = collect::<false>(
            std::slice::from_ref(statement),
            None,
            false,
            None,
            prepared.tokens(),
        );
        let advanced = collect::<true>(
            std::slice::from_ref(statement),
            None,
            false,
            None,
            prepared.tokens(),
        );
        assert_eq!(legacy.has_executed_lock, expected[index], "index {index}");
        assert_eq!(advanced.has_executed_lock, expected[index], "index {index}");
    }
}

#[test]
fn ambiguous_delete_targets_do_not_supply_trigger_evidence() {
    let statements = statements("trigger-write-boundaries.sql");
    let deletion = collect::<true>(&statements[..1], None, false, None, &[]);
    assert!(deletion.trigger_writes.is_empty());
    for statement in &statements[1..] {
        let facts = collect::<true>(std::slice::from_ref(statement), None, false, None, &[]);
        assert!(facts.dynamic_setting_name);
    }
}

#[test]
fn prelock_edges_reject_non_plain_targets_and_record_reversed_and_keys() {
    let statements = statements("prelock-edges.sql");
    for (index, statement) in statements.iter().enumerate() {
        let facts = collect::<true>(std::slice::from_ref(statement), None, true, None, &[]);
        match index {
            0..=3 | 5 | 6 => {
                assert!(facts.prelock_attempt, "index {index}");
                assert!(facts.prelock.is_none(), "index {index}");
            }
            4 => {
                let (row, only) = facts.prelock.expect("ONLY prelock");
                assert!(only);
                assert_eq!(row.relation.as_deref(), Some("accounts"));
                assert_eq!(row.key, Some(("id".into(), "$1".into())));
            }
            7 => {
                assert_eq!(facts.conditional_write_keys.len(), 2);
                assert_eq!(
                    facts.conditional_write_keys[0].key,
                    Some(("id".into(), "$1".into()))
                );
                assert_eq!(
                    facts.conditional_write_keys[1].key,
                    Some(("tenant_id".into(), "$2".into()))
                );
            }
            8..=13 => {
                assert!(facts.conditional_write_keys.is_empty(), "index {index}");
            }
            14 | 15 => {
                assert!(facts.linked_cte_locks.is_empty(), "index {index}");
            }
            16 => {
                assert_eq!(
                    facts.linked_cte_locks.get(&0),
                    Some(&super::CteWriteLink::RequiresNonNull("id".into()))
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn statement_lock_checks_cover_joins_order_by_schema_targets_and_aliases() {
    let checks = statement_checks("lock-statement-checks-coverage.sql");
    assert!(checks[0].is_empty());
    assert!(checks[1].is_empty());
    assert!(checks[2].is_empty());
    assert_eq!(checks[3], [super::StatementLockCheck::Guard]);
    assert!(checks[4].is_empty());
    assert_eq!(checks[5], [super::StatementLockCheck::Guard]);
    assert_eq!(checks[6], [super::StatementLockCheck::Guard]);
    assert_eq!(checks[7], [super::StatementLockCheck::Guard]);
    assert_eq!(checks[8], [super::StatementLockCheck::Guard]);
    assert_eq!(checks[9], [super::StatementLockCheck::Guard]);
    assert_eq!(checks[10], [super::StatementLockCheck::Guard]);
    assert!(matches!(
        checks[11].as_slice(),
        [super::StatementLockCheck::PriorValue { .. }]
    ));
    assert!(matches!(
        checks[12].as_slice(),
        [super::StatementLockCheck::PriorValue { .. }]
    ));
    assert!(matches!(
        checks[13].as_slice(),
        [super::StatementLockCheck::PriorValue { .. }]
    ));
    assert_eq!(checks[14], [super::StatementLockCheck::Guard]);
    assert_eq!(
        checks[15],
        [super::StatementLockCheck::RedundantSubquery {
            relation: "links".into(),
            column: "id".into(),
            only: false,
            requires_non_null: false,
        }]
    );
    assert_eq!(checks[16], [super::StatementLockCheck::Guard]);
}

#[test]
fn prior_cte_reference_count_includes_merge_source_only() {
    let checks = statement_checks("lock-statement-merge-references.sql");
    assert_eq!(checks.len(), 2);
    assert!(matches!(
        checks[0].as_slice(),
        [super::StatementLockCheck::PriorValue { .. }]
    ));
    assert_eq!(
        checks[1],
        [
            super::StatementLockCheck::Guard,
            super::StatementLockCheck::Guard
        ]
    );
}

#[test]
fn prior_cte_limits_must_keep_the_first_row() {
    let prior_value: Vec<_> = statement_checks("prior-value-cte-limits.sql")
        .into_iter()
        .map(|checks| {
            checks
                .iter()
                .any(|check| matches!(check, super::StatementLockCheck::PriorValue { .. }))
        })
        .collect();
    assert_eq!(prior_value, [false, false, true, true, true]);
}

#[test]
fn prior_cte_order_resolves_source_columns_and_counts_table_references() {
    let checks = statement_checks("prior-value-cte-order-and-references.sql");
    assert_eq!(checks.len(), 6);
    for index in [0, 1, 4] {
        assert!(
            matches!(
                checks[index].as_slice(),
                [super::StatementLockCheck::PriorValue { .. }]
            ),
            "{}: {:?}",
            index,
            checks[index]
        );
    }
    for index in [2, 3, 5] {
        assert_eq!(
            checks[index],
            [super::StatementLockCheck::Guard],
            "case {index}"
        );
    }
}

#[test]
fn guard_resolves_derived_table_sources_and_their_wait_policies() {
    let statements = statements("lock-guard-derived-table.sql");
    let checks: Vec<_> = statements
        .iter()
        .map(|statement| {
            collect::<true>(std::slice::from_ref(statement), None, false, None, &[])
                .statement_checks
        })
        .collect();
    use super::StatementLockCheck::Guard;
    assert_eq!(
        checks,
        [
            vec![Guard],
            vec![],
            vec![Guard],
            vec![],
            vec![Guard],
            vec![Guard]
        ]
    );
}

#[test]
fn drop_object_kinds_keep_catalog_invalidation_scoped() {
    let statements = statements("lock-write-ddl-object-kinds.sql");
    let evidence: Vec<_> = statements
        .iter()
        .map(|statement| {
            let facts = collect::<true>(std::slice::from_ref(statement), None, false, None, &[]);
            (
                facts.ddl_events,
                facts.index_dropped,
                facts.relation_identity_changed,
            )
        })
        .collect();
    assert_eq!(
        evidence,
        [
            (
                vec![super::DdlEvent::Change("accounts".into())],
                false,
                false
            ),
            (vec![], true, false),
            (vec![], false, true),
            (vec![], false, false),
        ]
    );
}
