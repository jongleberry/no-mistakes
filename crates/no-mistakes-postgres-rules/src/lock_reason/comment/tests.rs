use super::{parse_reason_text, reason_message, ReasonStatus};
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
        assert!(!reason_message("a.sql", 1, "for-update", status, "lock-reason").is_empty());
    }
}

#[test]
fn category_trim_matches_order_and_ux_without_accepting_other_values() {
    for text in [
        "lock-reason: prevents: deadlock; writer: rename; category: order.",
        "lock-reason: prevents: deadlock; writer: rename; category: order |",
        "lock-reason: prevents: deadlock; writer: rename; category: (order)",
        "lock-reason: prevents: deadlock; writer: rename; category: \"order\"",
        "lock-reason: prevents: deadlock; writer: rename; category: | order |",
    ] {
        assert_eq!(
            parse_reason_text("lock-reason:", text),
            ReasonStatus::MissingOther,
            "{text}"
        );
    }

    assert_eq!(
        parse_reason_text(
            "lock-reason:",
            "lock-reason: prevents: deadlock; writer: updateParent; category: order | other: fn_project"
        ),
        ReasonStatus::Valid
    );

    for text in [
        "lock-reason: prevents: slow response; writer: checkout; category: ux.",
        "lock-reason: prevents: slow response; writer: checkout; category: ux |",
    ] {
        assert_eq!(
            parse_reason_text("lock-reason:", text),
            ReasonStatus::Ux,
            "{text}"
        );
    }

    for text in [
        "lock-reason: prevents: deadlock; writer: rename; category: order-only",
        "lock-reason: prevents: deadlock; writer: rename; category: order | extra note",
        "lock-reason: prevents: deadlock; writer: rename; category: order/ux",
        "lock-reason: prevents: slow response; writer: checkout; category: ux-hint",
        "lock-reason: prevents: deadlock; writer: rename; category: _order_",
        "lock-reason: prevents: deadlock; writer: rename; category: ...",
    ] {
        assert_eq!(
            parse_reason_text("lock-reason:", text),
            ReasonStatus::Valid,
            "{text}"
        );
    }
}
