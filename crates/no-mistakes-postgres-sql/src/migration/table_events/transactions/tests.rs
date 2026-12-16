use super::{Command, Marker};

fn fixture(file: &str) -> String {
    std::fs::read_to_string(
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/table-event-forms")
            .join(file),
    )
    .unwrap()
}

fn marker(order: usize, command: Command) -> Marker {
    Marker {
        order: vec![order],
        command,
    }
}

fn retained_events(orders: &[Vec<usize>], markers: &[Marker]) -> Vec<bool> {
    let borrowed = orders.iter().map(Vec::as_slice).collect::<Vec<_>>();
    super::retained_events(&borrowed, markers, true)
}

#[test]
fn malformed_and_atomic_statements_are_not_transaction_markers() {
    let sql = fixture("invalid-transaction-markers.sql");
    let tokens = crate::parse::unicode::tokenize_raw_unicode(&sql);
    for (ordinal, statement) in tokens
        .split(|token| matches!(token.token, sqlparser::tokenizer::Token::SemiColon))
        .enumerate()
    {
        let code = statement
            .iter()
            .filter(|token| !matches!(token.token, sqlparser::tokenizer::Token::Whitespace(_)))
            .collect::<Vec<_>>();
        assert!(super::parse(&code, vec![ordinal]).is_none());
    }
}

#[test]
fn rollback_discards_only_events_inside_the_transaction() {
    let retained = retained_events(
        &[vec![0], vec![2], vec![4], vec![6]],
        &[
            marker(1, Command::Begin),
            marker(3, Command::Rollback),
            marker(5, Command::Begin),
            marker(7, Command::Commit),
        ],
    );
    assert_eq!(retained, [true, false, true, true]);
}

#[test]
fn transaction_chaining_starts_a_fresh_transaction() {
    let retained = retained_events(
        &[vec![2], vec![4], vec![7], vec![9]],
        &[
            marker(1, Command::Begin),
            marker(3, Command::CommitAndChain),
            marker(5, Command::Rollback),
            marker(6, Command::Begin),
            marker(8, Command::RollbackAndChain),
            marker(10, Command::Commit),
        ],
    );
    assert_eq!(retained, [true, false, false, true]);
}

#[test]
fn savepoint_rollback_keeps_prior_and_later_committed_events() {
    let retained = retained_events(
        &[vec![2], vec![4], vec![6], vec![9]],
        &[
            marker(1, Command::Begin),
            marker(3, Command::Savepoint("sp".into())),
            marker(7, Command::RollbackTo("sp".into())),
            marker(10, Command::Commit),
        ],
    );
    assert_eq!(retained, [true, false, false, true]);
}

#[test]
fn an_open_transaction_is_retained_conservatively() {
    assert_eq!(
        retained_events(&[vec![2]], &[marker(1, Command::Begin)]),
        [true]
    );
}

#[test]
fn unknown_locations_and_savepoints_are_kept_conservatively() {
    assert_eq!(
        retained_events(
            &[vec![usize::MAX], vec![2], vec![4]],
            &[
                marker(1, Command::Begin),
                marker(3, Command::RollbackTo("unknown".into())),
                marker(5, Command::Release("unknown".into())),
            ],
        ),
        [true, true, true]
    );
}

fn do_marker(do_ord: usize, inner_ord: usize, command: Command) -> Marker {
    Marker {
        order: vec![do_ord, inner_ord],
        command,
    }
}

#[test]
fn do_possible_commit_and_possible_rollback_retain_uncertain_events() {
    use super::EventRetention as R;

    let orders: &[&[usize]] = &[&[0, 1], &[0, 3]];
    let possible_commit_then_rollback = super::event_retention(
        orders,
        &[
            do_marker(0, 2, Command::PossibleCommit),
            do_marker(0, 4, Command::Rollback),
        ],
        true,
        |_| false,
    );
    assert_eq!(
        possible_commit_then_rollback,
        [R::PossibleRollback, R::Drop(1)]
    );

    let possible_rollback_alone = super::event_retention(
        &[&[0, 1]],
        &[do_marker(0, 2, Command::PossibleRollback)],
        true,
        |_| false,
    );
    assert_eq!(possible_rollback_alone, [R::PossibleRollback]);

    let possible_rollback_then_commit = super::event_retention(
        &[&[0, 1]],
        &[
            do_marker(0, 2, Command::PossibleRollback),
            do_marker(0, 3, Command::Commit),
        ],
        true,
        |_| false,
    );
    assert_eq!(possible_rollback_then_commit, [R::PossibleRollback]);

    let possible_rollback_then_rollback = super::event_retention(
        &[&[0, 1]],
        &[
            do_marker(0, 2, Command::PossibleRollback),
            do_marker(0, 3, Command::Rollback),
        ],
        true,
        |_| false,
    );
    assert_eq!(possible_rollback_then_rollback, [R::Drop(1)]);
}

#[test]
fn do_transaction_command_validation_rejects_assignments_and_keeps_chained_forms() {
    for (sql, expected) in [
        ("ROLLBACK", Some(false)),
        ("ROLLBACK WORK AND NO CHAIN", Some(false)),
        ("ROLLBACK AND CHAIN", Some(false)),
        ("ROLLBACK TO sp", None),
        ("COMMIT AND NO CHAIN", Some(true)),
        ("COMMIT WORK AND CHAIN", Some(true)),
        ("rollback := true", None),
        ("commit := false", None),
    ] {
        let tokens = crate::parse::unicode::tokenize_raw_unicode(sql);
        let code = tokens
            .iter()
            .filter(|t| !matches!(t.token, sqlparser::tokenizer::Token::Whitespace(_)))
            .collect::<Vec<_>>();
        assert_eq!(super::is_do_transaction_command(&code), expected, "{sql}");
    }
}

#[test]
fn repeated_begin_does_not_create_a_nested_transaction() {
    assert_eq!(
        retained_events(
            &[vec![4]],
            &[
                marker(1, Command::Begin),
                marker(2, Command::Begin),
                marker(5, Command::Rollback),
            ],
        ),
        [false]
    );
}
