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
