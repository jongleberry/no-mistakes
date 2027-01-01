use super::RULE_ID;

fn recursion_root() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/query-reached-per-item/recursion")
}

#[test]
fn recursion_option_reports_repeating_sinks_and_defaults_to_false() {
    crate::tests::ensure_installed();
    let root = recursion_root();
    let run = |config: &str| {
        no_mistakes_core::codebase::rules::run_check(&root, Some(&root.join(config)), None)
            .unwrap()
            .into_iter()
            .filter(|finding| finding.rule == RULE_ID)
            .collect::<Vec<_>>()
    };
    let default = run(".no-mistakes.yml");
    let off = run("off.yml");
    let on = run("on.yml");
    let exempt_cursor = run("on-exempt-cursor.yml");
    assert_eq!(default, off);
    assert_eq!(
        off.iter()
            .map(|f| (f.file.as_str(), f.line))
            .collect::<Vec<_>>(),
        [("src/direct.mts", 4)]
    );
    for (file, line, callee) in [
        ("src/direct.mts", 10, "viaRecursion"),
        ("src/mutual-a.mts", 7, "stepB"),
        ("src/mutual-b.mts", 5, "stepA"),
        ("src/paging.mts", 11, "readPages"),
        ("src/paging.mts", 21, "readPagesCountdown"),
        ("src/paging.mts", 31, "readPagesLiteralCap"),
        // Point 1: mutual recursion guard mismatch must NOT be dropped as once-only.
        ("src/mutual-guard-a.mts", 10, "guardStepB"),
        ("src/mutual-guard-b.mts", 4, "guardStepA"),
        // Point 2: spread/computed key after property must NOT be dropped as once-only.
        ("src/proofs.mts", 9, "spreadOverwrite"),
        ("src/proofs.mts", 20, "computedOverwrite"),
        // Point 3: passing undefined to defaulted param uses default (retry = true).
        ("src/proofs.mts", 27, "defaultRetry"),
        // Point 4: != null is non-nullish, not truthy; 0 is non-null.
        ("src/proofs.mts", 34, "nonNullZero"),
        // Reassigned or updated guarded parameters invalidate once-only proofs.
        ("src/proofs.mts", 42, "reassignedRetry"),
        ("src/proofs.mts", 50, "updatedAttempt"),
        ("src/proofs.mts", 61, "reassignedOptsMember"),
    ] {
        assert!(
            on.iter()
                .any(|f| f.file == file && f.line == line && f.import.as_deref() == Some(callee)),
            "missing expected finding {file}:{line} ({callee}): {on:#?}"
        );
    }
    let once = on
        .iter()
        .filter(|f| f.file == "src/once.mts")
        .map(|f| f.import.as_deref().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        once,
        std::collections::BTreeSet::from([
            "retrySpreadBefore",
            "ensureOptions",
            "omitRefresh",
            "sinkInElseBranch",
            "retryViaConst",
            "retryAndGuard",
            "retryOrEarlyReturn",
            "retrySwapped",
            "retryNullish",
            "retryMemberGuards",
            "retryNegativeBound"
        ])
    );
    assert!(
        !on.iter().any(|f| f.file == "src/no-sink.mts"),
        "expected no-sink.mts to stay quiet: {on:#?}"
    );
    assert!(
        !exempt_cursor.iter().any(|f| f.file == "src/paging.mts"),
        "expected paging.mts to be exempt under on-exempt-cursor.yml: {exempt_cursor:#?}"
    );
}

#[test]
fn recursion_facts_are_only_collected_when_requested() {
    crate::tests::ensure_installed();
    let file = recursion_root().join("src/direct.mts");
    let facts_off = no_mistakes_core::codebase::ts_source::facts::collect_ts_facts(
        std::slice::from_ref(&file),
        no_mistakes_core::codebase::ts_source::facts::TsFactPlan {
            per_item_calls: true,
            query_chunk_proofs: true,
            ..no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports()
        },
    );
    assert!(
        facts_off
            .get(&file)
            .unwrap()
            .recursion_facts
            .call_facts
            .is_empty(),
        "recursion_facts should stay empty when plan.recursion_facts is false"
    );
    let facts_on = no_mistakes_core::codebase::ts_source::facts::collect_ts_facts(
        std::slice::from_ref(&file),
        no_mistakes_core::codebase::ts_source::facts::TsFactPlan {
            per_item_calls: true,
            query_chunk_proofs: true,
            recursion_facts: true,
            ..no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports()
        },
    );
    assert!(
        !facts_on
            .get(&file)
            .unwrap()
            .recursion_facts
            .call_facts
            .is_empty(),
        "recursion_facts should populate when plan.recursion_facts is true"
    );
}
