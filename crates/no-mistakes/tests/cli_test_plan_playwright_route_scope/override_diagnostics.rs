#[test]
fn overriding_spread_and_computed_key_point_to_property_and_retain_opaque_remedy() {
    let base = fixture("playwright-override-diagnostics");
    for (variant, expected_line, expected_snippet, is_opaque) in [
        ("conditional-testdir", 3, "spread after projects", false),
        ("computed-key", 4, "computed key after projects", false),
        ("imported-override", 5, "spread after projects", false),
        ("root-spread-no-projects", 4, "dynamic spread can override", false),
        ("root-computed-no-projects", 4, "computed key can override", false),
        ("opaque-array", 4, "Use an inline array of project objects.", true),
    ] {
        let root = base.join(variant);
        let plan = report_at_root(
            &root,
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "app/orders/page.tsx",
            ],
        );
        assert_eq!(plan["fallback_triggered"], true, "{variant}: {plan}");
        let warning = &plan["warnings"][0];
        assert_eq!(warning["file"], "playwright.config.ts", "{warning}");
        assert_eq!(warning["line"], expected_line, "{warning}");
        let message = warning["message"].as_str().unwrap();
        assert!(message.contains(expected_snippet), "{variant}: {message}");
        if !is_opaque {
            assert!(!message.contains("inline array"), "{variant}: {message}");
        }

        let strict = run(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "app/orders/page.tsx",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{variant}");
        let stderr = String::from_utf8_lossy(&strict.stderr);
        assert!(
            stderr.contains(&format!("playwright.config.ts:{expected_line}:")),
            "{variant}: {stderr}"
        );
        assert!(stderr.contains(expected_snippet), "{variant}: {stderr}");

        let graph = report_at_root(
            &root,
            &["dependents", "app/orders/page.tsx", "--relationship", "route"],
        );
        let diagnostic = &graph["diagnostics"][0];
        assert_eq!(diagnostic["kind"], "unresolved-playwright-projects", "{graph}");
        assert_eq!(diagnostic["config"], "playwright.config.ts", "{graph}");
        let detail = diagnostic["detail"].as_str().unwrap();
        assert!(detail.contains(expected_snippet), "{variant}: {detail}");
        if is_opaque {
            assert!(
                !detail.contains("(line "),
                "{variant}: opaque array keeps legacy detail: {detail}"
            );
        } else {
            assert!(
                detail.contains(&format!("(line {expected_line})")),
                "{variant}: {detail}"
            );
            assert!(!detail.contains("inline array"), "{variant}: {detail}");
        }
    }
}
