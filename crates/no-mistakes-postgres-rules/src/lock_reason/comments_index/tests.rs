use super::CommentIndex;
use crate::lock_reason::comment::{parse_reason_text, ReasonStatus};
use crate::lock_reason::tests::{fixture, parse_ts_index};
#[test]
fn ts_statement_bounds_exclude_reasons_from_other_same_line_statements() {
    let ts = saved!("previous.ts");
    let index = parse_ts_index(ts);
    let take_lock_offset = ts.find("takeLock").unwrap() as u32;
    assert_eq!(
        index.status_for_ts_offset(1, take_lock_offset),
        ReasonStatus::Absent
    );

    let ts_same_stmt = saved!("inside.ts");
    let idx_same = parse_ts_index(ts_same_stmt);
    assert_eq!(
        idx_same.status_for_ts_offset(1, ts_same_stmt.find("takeLock").unwrap() as u32),
        ReasonStatus::Valid
    );

    let ts_later_stmt = saved!("later.ts");
    let idx_later = parse_ts_index(ts_later_stmt);
    assert_eq!(idx_later.status_for_ts_offset(1, 0), ReasonStatus::Absent);

    let ts_trailing = saved!("trailing.ts");
    let idx_trailing = parse_ts_index(ts_trailing);
    assert_eq!(
        idx_trailing.status_for_ts_offset(1, ts_trailing.find("takeLock").unwrap() as u32),
        ReasonStatus::Valid
    );
    assert_eq!(
        idx_trailing.status_for_ts_offset(1, 999),
        ReasonStatus::Valid
    );
}

#[test]
fn sql_helper_without_semicolon_scans_to_statement_end() {
    let sql = saved!("helper.sql");
    let index = CommentIndex::for_sql(sql);
    assert_eq!(index.status_for_sql_line(1, 8), ReasonStatus::Valid);
}

#[test]
fn dollar_sign_inside_identifier_does_not_start_dollar_quote() {
    let sql = saved!("identifier.sql");
    let index = CommentIndex::for_sql(sql);
    assert_eq!(index.status_for_sql_statement(3, 1, 3), ReasonStatus::Valid);
}

#[test]
fn multibyte_utf8_in_sql_literals_preserves_character_columns() {
    let quoted = saved!("quoted.sql");
    let idx_quoted = CommentIndex::for_sql(quoted);
    assert_eq!(
        idx_quoted.status_for_sql_statement(1, 12, 1),
        ReasonStatus::Valid
    );

    let dollar = saved!("dollar.sql");
    let idx_dollar = CommentIndex::for_sql(dollar);
    assert_eq!(
        idx_dollar.status_for_sql_statement(1, 14, 1),
        ReasonStatus::Valid
    );
}

#[test]
fn ts_regex_literals_with_quotes_do_not_swallow_following_reasons() {
    let ts = saved!("regex.ts");
    let index = parse_ts_index(ts);
    let offset = ts.find("takeLock").unwrap() as u32;
    assert_eq!(index.status_for_ts_offset(6, offset), ReasonStatus::Valid);
    assert_eq!(
        parse_ts_index(saved!("bad-regex.ts")).status_for_ts_line(2),
        ReasonStatus::Absent
    );
}

#[test]
fn repeated_labels_and_multiple_tags_cannot_satisfy_empty_fields() {
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: duplicates; writer:\nlock-reason: prevents: ; writer: worker"
        ),
        ReasonStatus::MissingPrevents
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: ; prevents: ; writer: worker"
        ),
        ReasonStatus::MissingPrevents
    );
    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: ;\nlock-reason: prevents: dup; writer: worker"
        ),
        ReasonStatus::Valid
    );
}

#[test]
fn multiline_ts_calls_and_sql_suffix_after_semicolon_find_reasons() {
    let multiline = saved!("multiline.ts");
    let idx = parse_ts_index(multiline);
    assert_eq!(idx.status_for_ts_offset(1, 0), ReasonStatus::Valid);
    assert_eq!(idx.status_for_ts_offset(0, 0), ReasonStatus::Absent);
    assert_eq!(idx.status_for_ts_offset(99, 0), ReasonStatus::Absent);

    let unclosed = saved!("unclosed.ts");
    assert_eq!(
        parse_ts_index(unclosed).status_for_ts_offset(1, 0),
        ReasonStatus::Absent
    );

    let separate = saved!("separate.ts");
    let idx_sep = parse_ts_index(separate);
    assert_eq!(idx_sep.status_for_ts_offset(1, 0), ReasonStatus::Absent);

    let no_paren = saved!("no-paren.ts");
    let idx_np = parse_ts_index(no_paren);
    assert_eq!(idx_np.status_for_ts_offset(1, 0), ReasonStatus::Absent);

    let sql = saved!("suffix.sql");
    let sql_idx = CommentIndex::for_sql(sql);
    assert_eq!(sql_idx.status_for_sql_line(2, 3), ReasonStatus::Valid);
}

#[test]
fn regex_literal_parens_do_not_end_the_call_extent() {
    let source = std::fs::read_to_string(fixture("local-origin").join("src/app.ts")).unwrap();
    let offset = source.find("reserveJob(\n").unwrap();
    let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(&source, offset);
    let index = parse_ts_index(&source);
    assert_eq!(
        index.status_for_ts_offset(line as usize, offset as u32),
        ReasonStatus::Valid
    );
}
