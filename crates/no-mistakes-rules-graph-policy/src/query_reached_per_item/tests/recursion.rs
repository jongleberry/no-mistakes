use super::*;

#[test]
fn recursion_option_reports_repeating_sinks_and_defaults_to_false() {
    crate::tests::ensure_installed();
    let root = root().parent().unwrap().join("recursion");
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
    // Default/off only reports the loop in direct.mts.
    assert_eq!(
        off.iter()
            .map(|f| (f.file.as_str(), f.line))
            .collect::<Vec<_>>(),
        [("src/direct.mts", 4)]
    );
    // Enabled reports direct recursion, mutual recursion across two files,
    // recursive paging (when cursor exemption is off), and unanalyzable guards.
    assert!(
        on.iter().any(|f| f.file == "src/direct.mts"
            && f.line == 10
            && f.import.as_deref() == Some("viaRecursion")),
        "missing direct recursion finding: {on:#?}"
    );
    assert!(
        on.iter().any(|f| f.file == "src/mutual-a.mts"
            && f.line == 7
            && f.import.as_deref() == Some("stepB")),
        "missing mutual-a finding: {on:#?}"
    );
    assert!(
        on.iter().any(|f| f.file == "src/mutual-b.mts"
            && f.line == 5
            && f.import.as_deref() == Some("stepA")),
        "missing mutual-b finding: {on:#?}"
    );
    assert!(
        on.iter().any(|f| f.file == "src/paging.mts"
            && f.line == 11
            && f.import.as_deref() == Some("readPages")),
        "missing paging finding with exemptCappedCursorPageReads=false: {on:#?}"
    );
    // Quiet cases: one-time tx client self-call, single retries, and recursion without a sink.
    assert!(
        !on.iter().any(|f| f.file == "src/once.mts"),
        "expected once.mts to stay quiet: {on:#?}"
    );
    assert!(
        !on.iter().any(|f| f.file == "src/no-sink.mts"),
        "expected no-sink.mts to stay quiet: {on:#?}"
    );
    // Recursive capped cursor paging is exempted when exemptCappedCursorPageReads is true.
    assert!(
        !exempt_cursor.iter().any(|f| f.file == "src/paging.mts"),
        "expected paging.mts to be exempt under on-exempt-cursor.yml: {exempt_cursor:#?}"
    );
}
