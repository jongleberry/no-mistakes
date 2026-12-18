use super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report, rules_path};

#[test]
fn postgres_executor_recall_check_json_snapshot() {
    let registry = "postgres-no-mutable-sql-registry";
    let lock = "postgres-lock-ordering";
    assert_saved_fixture(
        "postgres_executor_recall",
        &[
            (
                "registry_writer_alias_sink_direct",
                rules_path(registry, "fixture", "fail-reexport-writer-only"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_reexport_both_routes",
                rules_path(registry, "fixture", "fail-reexport-alias"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_named_writer_namespace_sink",
                rules_path(registry, "fixture", "alias-named-writer-namespace-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_namespace_writer_named_sink",
                rules_path(registry, "fixture", "alias-namespace-writer-named-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_require_writer_named_sink",
                rules_path(registry, "fixture", "alias-require-writer-named-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "registry_named_writer_require_sink",
                rules_path(registry, "fixture", "alias-named-writer-require-sink"),
                rules_path(registry, "configs", "registry.yml"),
            ),
            (
                "malformed_dollar_token_stays_visible",
                rules_path(lock, "fixture", "fail-invalid-dollar-token"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "unclosed_sql_comment_preserves_exemption",
                rules_path(lock, "fixture", "pass-unclosed-sql-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "lock_whitespace_and_comments",
                rules_path(lock, "fixture", "fail-lock-trivia"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "source_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-source-string-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-sql-string-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "long_source_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-long-source-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "dollar_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-dollar-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "tagged_dollar_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-tagged-dollar-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "unicode_dollar_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-unicode-dollar-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "ordinary_backslash_sql_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-ordinary-backslash-sql-string"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "escape_string_marker_still_fails",
                rules_path(lock, "fixture", "fail-escape-string-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "backslash_adjacent_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-backslash-adjacent-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "long_source_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-long-source-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "dollar_adjacent_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-dollar-adjacent-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "nested_sql_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-nested-sql-comment"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "source_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-source-comment-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
            (
                "sql_comment_marker_exempts",
                rules_path(lock, "fixture", "pass-sql-comment-marker"),
                rules_path(lock, "configs", "default.yml"),
            ),
        ],
    );
}

#[test]
fn silent_executors_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let reports = assert_saved_fixture_report(
        "postgres_silent_executors",
        &[(
            "choices",
            rules_path(rule, "fixture", "silent-executors"),
            rules_path(rule, "configs", "silent-executors.yml"),
        )],
        &[],
        &["--only", rule, "--effort", "max"],
    );
    let report = &reports["choices"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let gaps = report["unprovenMemberQuerySites"].as_array().unwrap();
    for (file, lines) in [
        ("full.ts", &[17][..]),
        ("borrowed.ts", &[16]),
        (
            "variants.ts",
            &[5, 11, 17, 22, 23, 30, 31, 32, 38, 39, 46, 47, 48],
        ),
    ] {
        for &line in lines {
            let matches = |site: &serde_json::Value| site["file"] == file && site["line"] == line;
            let analyzed = findings
                .iter()
                .any(|site| matches(site) && site["rule"] == rule);
            let unproven = gaps.iter().any(|site| {
                matches(site)
                    && site["reason"]
                        .as_str()
                        .is_some_and(|reason| !reason.is_empty())
            });
            assert_ne!(analyzed, unproven, "{file}:{line}");
        }
    }
}

#[test]
fn silent_executors_review_check_json_snapshot() {
    let rule = "postgres-no-offset";
    assert_saved_fixture_report(
        "postgres_silent_executors_review",
        &[(
            "review",
            rules_path(rule, "fixture", "silent-executors-review"),
            rules_path(rule, "configs", "silent-executors.yml"),
        )],
        &[],
        &["--only", rule, "--effort", "max"],
    );
}
