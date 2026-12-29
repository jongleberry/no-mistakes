#[test]
fn playwright_unresolved_project_migrations_clear_strict_impacted_checks() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-unresolved-migrations");
    let root_str = root.to_str().unwrap();
    for pair in ["computed-root", "opaque-spread", "conditional-fields"] {
        let before = format!("{pair}.before.yml");
        let strict = run(&[
            "--jobs", "1", "impacted-checks", "--root", root_str, "--config", &before,
            "--changed-file", "src/unrelated.ts", "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{pair} before");
        assert!(strict.stdout.is_empty(), "{pair} before");

        let after = format!("{pair}.after.yml");
        let fixed = run(&[
            "--jobs", "1", "impacted-checks", "--root", root_str, "--config", &after,
            "--changed-file", "src/unrelated.ts", "--json",
        ]);
        assert!(fixed.status.success(), "{}", String::from_utf8_lossy(&fixed.stderr));
        let report: serde_json::Value = serde_json::from_str(&stdout(&fixed)).unwrap();
        assert_eq!(report["fallback_triggered"], false, "{pair} after");
    }
}
