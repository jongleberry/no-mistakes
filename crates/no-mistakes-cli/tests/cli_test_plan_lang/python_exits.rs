use super::{fixture, plan, selected, DEFAULT};

#[test]
fn python_early_exits_reach_cleanup_without_falling_through() {
    let root = fixture("python-exit-protected");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        selected(&report),
        [
            "app/test_break.py",
            "app/test_continue.py",
            "app/test_direct.py",
            "app/test_else.py",
            "app/test_handler.py",
            "app/test_inline.py",
            "app/test_match.py",
            "app/test_nested.py",
            "app/test_raise.py",
            "app/test_return.py",
            "app/test_suppressed.py",
        ]
    );
}

#[test]
fn python_nonempty_loop_preserves_untouched_path() {
    let root = fixture("python-exit-nonempty");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    assert_eq!(
        selected(&report),
        [
            "app/test_break.py",
            "app/test_continue.py",
            "app/test_direct.py",
            "app/test_inline.py",
            "app/test_skip.py",
        ]
    );
}

#[test]
fn python_scans_requests_and_reads_after_exits() {
    let root = fixture("python-exit-tails");
    let routes = plan(&root, DEFAULT, "app/routes.py", &[]);
    let data = plan(&root, DEFAULT, "app/lantern.txt", &[]);
    assert_eq!(routes["fallback_triggered"], false);
    assert_eq!(data["fallback_triggered"], false);
    assert_eq!(
        selected(&routes),
        [
            "app/test_break.py",
            "app/test_continue.py",
            "app/test_direct.py",
            "app/test_inline.py",
            "app/test_raise.py",
            "app/test_return.py",
        ]
    );
    assert_eq!(
        selected(&data),
        [
            "app/test_break.py",
            "app/test_continue.py",
            "app/test_raise.py",
            "app/test_return.py",
        ]
    );
}

#[test]
fn python_preserves_prefixes_and_resumes_jumps_after_cleanup() {
    let root = fixture("python-pending-exits");
    let report = plan(&root, DEFAULT, "app/routes.py", &[]);
    assert_eq!(report["fallback_triggered"], false);
    // test_replaced is absent because finally replaces continue with break.
    assert_eq!(
        selected(&report),
        [
            "app/test_after_break.py",
            "app/test_cleanup_loop.py",
            "app/test_direct.py",
            "app/test_except_break.py",
            "app/test_except_continue.py",
            "app/test_except_return.py",
            "app/test_inline.py",
            "app/test_joined.py",
            "app/test_joined_break.py",
            "app/test_joined_continue.py",
            "app/test_match.py",
            "app/test_nested_break.py",
            "app/test_nested_continue.py",
            "app/test_nested_loop.py",
            "app/test_nested_raise.py",
            "app/test_nested_return.py",
            "app/test_override.py",
            "app/test_resume.py",
            "app/test_suppress_break.py",
            "app/test_suppress_continue.py",
            "app/test_suppress_return.py",
        ]
    );
}
