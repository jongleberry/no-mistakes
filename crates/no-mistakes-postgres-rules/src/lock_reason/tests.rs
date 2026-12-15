use super::comment;
use super::comment::{parse_reason_text, ReasonStatus};
use super::comments_index::CommentIndex;
use std::path::{Path, PathBuf};
use std::sync::Arc;
pub(super) fn parse_ts_index(source: &str) -> CommentIndex {
    use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
    no_mistakes_ts_facts::ast::with_recovered_program_status_observed(
        Path::new("fixture.ts"),
        Arc::from(source),
        || {},
        |program, source, _, _| {
            let spans: Vec<_> = program
                .comments
                .iter()
                .map(|c| (c.span.start, c.span.end))
                .collect();
            let syntax = LockReasonSyntax::collect(source, program);
            let locks = super::comments_index::LockSites {
                calls: syntax.call_ends.keys().copied().collect(),
                ..Default::default()
            };
            CommentIndex::for_ts(source, &syntax, &spans, &locks)
        },
    )
    .unwrap()
}

pub(super) fn fixture(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-reason/fixture")
        .join(scenario)
}

#[test]
fn parses_valid_and_incomplete_lock_reason_comments() {
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: double refund; writer: refund worker retry"
        ),
        ReasonStatus::Valid
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "LOCK-REASON: WRITER: job runner; PREVENTS: duplicate claim"
        ),
        ReasonStatus::Valid
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "*\n * lock-reason:\n * prevents: double debit\n * writer: retry worker\n"
        ),
        ReasonStatus::Valid
    );
    assert_eq!(
        parse_reason_text("lock-reason:", "lock-reason: writer: refund worker retry"),
        ReasonStatus::MissingPrevents
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: ; writer: refund worker retry"
        ),
        ReasonStatus::MissingPrevents
    );
    assert_eq!(
        parse_reason_text("lock-reason:", "lock-reason: prevents: double refund"),
        ReasonStatus::MissingWriter
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: double refund; writer:   "
        ),
        ReasonStatus::MissingWriter
    );
    assert_eq!(
        parse_reason_text("lock-reason:", "lock-reason: needed for consistency"),
        ReasonStatus::MissingBoth
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "no-mistakes: deadlock-safe -- ordered by account_id"
        ),
        ReasonStatus::Absent
    );
    assert_eq!(
        parse_reason_text("lock-reason:", "my-lock-reason: prevents: a; writer: b"),
        ReasonStatus::Absent
    );
    assert_eq!(
        parse_reason_text("lock-reason:", "lock-reason: reprevents: a; cowriter: b"),
        ReasonStatus::MissingBoth
    );
}

#[test]
fn comment_index_respects_sql_and_ts_boundaries_and_string_literals() {
    let sql = saved!("boundaries.sql");
    let index = CommentIndex::for_sql(sql);
    assert_eq!(index.status_for_sql_statement(2, 1, 2), ReasonStatus::Valid);
    assert_eq!(
        index.status_for_sql_statement(2, 30, 2),
        ReasonStatus::Absent
    );
    assert_eq!(
        index.status_for_sql_statement(3, 1, 3),
        ReasonStatus::Absent
    );
    assert_eq!(index.status_for_sql_statement(5, 1, 5), ReasonStatus::Valid);
    assert_eq!(
        index.status_for_sql_statement(8, 1, 8),
        ReasonStatus::Absent
    );
    assert_eq!(
        index.status_for_sql_statement(9, 1, 9),
        ReasonStatus::Absent
    );
    assert_eq!(
        index.status_for_sql_statement(9, 30, 9),
        ReasonStatus::Valid
    );

    let ts = saved!("boundaries.ts");
    let ts_index = parse_ts_index(ts);
    assert_eq!(ts_index.status_for_ts_line(3), ReasonStatus::Valid);
    assert_eq!(ts_index.status_for_ts_line(5), ReasonStatus::Absent);
}

#[test]
fn lexers_cover_escapes_dollar_quotes_templates_and_unterminated_inputs() {
    let sql = saved!("lexer.sql");
    let sql_index = CommentIndex::for_sql(sql);
    assert_eq!(
        sql_index.status_for_sql_statement(1, 1, 5),
        ReasonStatus::Absent
    );
    assert_eq!(
        sql_index.status_for_sql_statement(10, 1, 10),
        ReasonStatus::Valid
    );
    assert_eq!(
        CommentIndex::for_sql(saved!("open-comment.sql")).status_for_sql_statement(1, 1, 1),
        ReasonStatus::Absent
    );

    let ts = saved!("lexer.ts");
    let ts_index = parse_ts_index(ts);
    assert_eq!(ts_index.status_for_ts_line(3), ReasonStatus::Valid);
    assert_eq!(ts_index.status_for_ts_line(5), ReasonStatus::Absent);
    assert_eq!(
        parse_ts_index(saved!("open-template.ts")).status_for_ts_line(1),
        ReasonStatus::Absent
    );
    assert_eq!(
        parse_ts_index(saved!("open-comment.sql")).status_for_ts_line(1),
        ReasonStatus::Absent
    );
}

#[test]
fn reason_status_merge_and_multi_tag_parsing_cover_all_branches() {
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: incomplete\nlock-reason: prevents: dup; writer: worker"
        ),
        ReasonStatus::Valid
    );
    assert_eq!(
        ReasonStatus::Absent.merge(ReasonStatus::MissingBoth),
        ReasonStatus::MissingBoth
    );
    assert_eq!(
        ReasonStatus::MissingBoth.merge(ReasonStatus::Absent),
        ReasonStatus::MissingBoth
    );
    assert_eq!(
        ReasonStatus::MissingBoth.merge(ReasonStatus::MissingWriter),
        ReasonStatus::MissingWriter
    );
    assert_eq!(
        ReasonStatus::MissingWriter.merge(ReasonStatus::MissingBoth),
        ReasonStatus::MissingWriter
    );
    assert_eq!(
        ReasonStatus::MissingWriter.merge(ReasonStatus::MissingPrevents),
        ReasonStatus::MissingPrevents
    );
    assert_eq!(
        ReasonStatus::MissingPrevents.merge(ReasonStatus::MissingWriter),
        ReasonStatus::MissingPrevents
    );
    assert_eq!(
        ReasonStatus::MissingPrevents.merge(ReasonStatus::Valid),
        ReasonStatus::Valid
    );
    assert_eq!(
        ReasonStatus::Valid.merge(ReasonStatus::Absent),
        ReasonStatus::Valid
    );
    for status in [
        ReasonStatus::Absent,
        ReasonStatus::MissingBoth,
        ReasonStatus::MissingPrevents,
        ReasonStatus::MissingWriter,
        ReasonStatus::Valid,
    ] {
        assert!(
            !comment::reason_message("a.sql", 1, "for-update", status, "lock-reason").is_empty()
        );
    }
}

#[test]
fn standalone_arrows_keep_their_own_lock_reasons() {
    use ReasonStatus::{Absent, Valid};

    for (file, expected) in [
        ("locks.ts", &[Valid, Absent, Valid][..]),
        (
            "leading.ts",
            &[
                Valid, Absent, Valid, Absent, Valid, Valid, Absent, Valid, Absent,
            ][..],
        ),
        (
            "trailing.ts",
            &[Absent, Valid, Valid, Valid, Absent, Valid, Absent][..],
        ),
    ] {
        let source = std::fs::read_to_string(fixture("standalone-arrow-scope").join(file)).unwrap();
        let index = parse_ts_index(&source);
        let statuses: Vec<_> = source
            .match_indices("takeLock(id)")
            .map(|(offset, _)| {
                let line = source[..offset].lines().count();
                index.status_for_ts_offset(line, offset as u32)
            })
            .collect();
        assert_eq!(statuses, expected, "{file}");
    }
}
#[test]
fn repeated_custom_field_markers_can_start_another_reason_on_the_same_line() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-reason/fixture/source-map-fallbacks/repeated-field.sql"
    ));
    let index = CommentIndex::for_sql(sql).with_marker("writer");
    assert_eq!(index.status_for_sql_statement(2, 1, 2), ReasonStatus::Valid);
}
