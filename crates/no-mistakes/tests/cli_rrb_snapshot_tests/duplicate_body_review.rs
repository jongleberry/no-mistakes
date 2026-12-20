use super::{assert_saved_fixture_report, c, duplicate_bodies_cli, duplicate_body_baseline::check};
use std::fs;

#[test]
fn test_no_duplicate_bodies_prunes_the_ignore_mode_upgrade_baseline() {
    let (_, fixture, _) = c(
        "ignore mode upgrade",
        "test-no-duplicate-bodies/review/audit-upgrade",
        "ignore.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let config = root.join("ignore.yml");
    let kind = "advisory:invalid-disable-directive";
    let report = check(root, &config, &[], 1);
    assert_eq!(report["baselineRatchet"]["counts"][kind]["stale"], 1);
    assert_eq!(report["advisories"], serde_json::json!([]));
    check(root, &config, &["--write-baseline"], 0);
    check(root, &config, &[], 0);
}

#[test]
fn test_no_duplicate_bodies_audit_baseline_accepts_normalized_javascript_lines() {
    let (_, fixture, _) = c(
        "JavaScript line endings",
        "test-no-duplicate-bodies/review/audit",
        "rewrite.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let config = root.join("rewrite.yml");
    let kind = "advisory:invalid-disable-directive";
    let written = check(root, &config, &["--write-baseline"], 0);
    assert_eq!(written["baselineRatchet"]["counts"][kind]["baselined"], 1);
    fs::copy(root.join("lf-example.js"), root.join("audit.test.js")).unwrap();
    let report = check(root, &config, &[], 0);
    assert_eq!(report["baselineRatchet"]["counts"][kind]["baselined"], 1);
}

#[test]
fn test_no_duplicate_bodies_writes_and_prunes_sibling_audit_baselines() {
    let (_, fixture, _) = c(
        "sibling directive",
        "test-no-duplicate-bodies/review/sibling/request",
        "review-audit.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(fixture.parent().unwrap());
    let root = saved.path().join("request");
    let config = root.join("review-audit.yml");
    let kind = "advisory:unused-disable-directive";
    let report = check(&root, &config, &["--write-baseline"], 0);
    assert_eq!(report["baselineRatchet"]["counts"][kind]["baselined"], 1);
    let entry = &report["baselineRatchet"]["baselined"][0];
    assert!(
        entry["file"].as_str().unwrap().starts_with("@project/"),
        "{entry}"
    );
    check(&root, &config, &[], 0);
    fs::copy(
        saved.path().join("shifted-second.js"),
        saved.path().join("external/tests/review-audit.js"),
    )
    .unwrap();
    let report = check(&root, &config, &[], 1);
    assert_eq!(report["baselineRatchet"]["counts"][kind]["stale"], 1);
}

#[test]
fn test_no_duplicate_bodies_defers_unused_directives_in_the_incomplete_application() {
    let fixture = c(
        "partial",
        "test-no-duplicate-bodies/review/partial-scope",
        ".no-mistakes.yml",
    );
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_review_partial",
        &[fixture],
        &[],
        &[],
    );
    let report = &reports["partial"]["report"];
    assert_eq!(report["incomplete"][0]["file"], "broken.test.js");
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["file"], "other.test.js");
    assert_eq!(findings[0]["rule"], "unused-disable-directive");
}

#[test]
fn test_no_duplicate_bodies_rejects_hash_comments_after_a_fatal_parse() {
    let (_, root, config) = c(
        "invalid JavaScript comment",
        "test-no-duplicate-bodies/review/fatal",
        "invalid-hash.yml",
    );
    let report = check(&root, &config, &[], 1);
    assert_eq!(report["incomplete"][0]["file"], "invalid-hash.js");
}

#[test]
fn test_no_duplicate_bodies_omits_github_file_properties_for_incomplete_sibling_checks() {
    let (_, root, config) = c(
        "incomplete sibling",
        "test-no-duplicate-bodies/review/sibling/request",
        "review-broken.yml",
    );
    let report = check(&root, &config, &[], 1);
    let file = report["incomplete"][0]["file"].as_str().unwrap();
    assert!(file.ends_with("/external/tests/review-broken.js"), "{file}");
    let output = duplicate_bodies_cli(&root, &config, "github");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let annotation = String::from_utf8(output.stdout).unwrap();
    assert!(
        annotation.starts_with("::error title=test-no-duplicate-bodies::"),
        "{annotation}"
    );
}

#[test]
fn test_no_duplicate_bodies_reports_playwright_inline_overloads_and_renders_filenames_literally() {
    let fixture = c(
        "registrations",
        "test-no-duplicate-bodies/review/playwright",
        ".no-mistakes.yml",
    );
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_review_playwright",
        std::slice::from_ref(&fixture),
        &[],
        &[],
    );
    let report = &reports["registrations"]["report"];
    let (_, root, config) = fixture;
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{report}");
    let messages = findings
        .iter()
        .map(|finding| finding["message"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    for expected in [
        "expected failure",
        "short prefix",
        "long prefix",
        "retained\u{202e}.test.js",
    ] {
        assert!(messages.contains(expected), "{messages}");
    }
    assert!(!messages.contains("unsupported"), "{messages}");
    for format in ["human", "md"] {
        let output = duplicate_bodies_cli(&root, &config, format);
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(!text.contains('\u{202e}'), "{text}");
        assert!(text.contains("u{202e}"), "{text}");
    }
}

#[test]
fn test_no_duplicate_bodies_shares_suppression_parses_with_runner_policy() {
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_worker_ownership",
        &[c(
            "directive-bearing tests",
            "test-no-duplicate-bodies/review/worker-ownership",
            ".no-mistakes.yml",
        )],
        &[],
        &["--include-suppressed"],
    );
    let report = &reports["directive-bearing tests"]["report"];
    assert!(report["incomplete"].is_null(), "{report}");
    assert_eq!(report["rules"][0]["rule"], "vitest-project-policy");
    assert_eq!(
        report["suppressed"].as_array().unwrap().len(),
        3,
        "{report}"
    );
}

#[test]
fn test_no_duplicate_bodies_accepts_commonjs_wrapper_and_transpiled_module_syntax() {
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_package_mode",
        &[c(
            "package modes",
            "test-no-duplicate-bodies/review/package-mode",
            ".no-mistakes.yml",
        )],
        &[],
        &["--include-suppressed"],
    );
    let report = &reports["package modes"]["report"];
    let incomplete = report["incomplete"].as_array().unwrap();
    let incomplete_files = incomplete
        .iter()
        .map(|failure| failure["file"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        incomplete_files,
        ["malformed/wrapper.test.js", "nested/wrapper.test.js"].into(),
        "{report}"
    );
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 2, "{report}");
    assert_eq!(findings[0]["file"], "new-target.test.js");
    assert_eq!(findings[1]["file"], "transpiled.test.js");
}

#[test]
fn test_no_duplicate_bodies_compares_registered_callbacks_and_playwright_chains() {
    assert_saved_fixture_report(
        "test_no_duplicate_bodies_overloads",
        &[c(
            "overloads",
            "test-no-duplicate-bodies/review/overloads",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
}

#[test]
fn test_no_duplicate_bodies_distinguishes_referenced_callbacks_from_options() {
    assert_saved_fixture_report(
        "test_no_duplicate_bodies_references",
        &[
            c(
                "references",
                "test-no-duplicate-bodies/review/references",
                ".no-mistakes.yml",
            ),
            c(
                "suite options",
                "test-no-duplicate-bodies/review/suite-options",
                ".no-mistakes.yml",
            ),
            c(
                "omitted",
                "test-no-duplicate-bodies/review/omitted",
                ".no-mistakes.yml",
            ),
        ],
        &[],
        &[],
    );
}

#[test]
fn test_no_duplicate_bodies_groups_repeated_extensions_within_their_suite() {
    assert_saved_fixture_report(
        "test_no_duplicate_bodies_prefix_groups",
        &[c(
            "prefix groups",
            "test-no-duplicate-bodies/review/prefix-groups",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
}

#[test]
fn test_no_duplicate_bodies_preserves_suppressed_pair_baselines_for_tied_titles() {
    assert_saved_fixture_report(
        "test_no_duplicate_bodies_prefix_ties",
        &[c(
            "prefix ties",
            "test-no-duplicate-bodies/review/prefix-ties",
            ".no-mistakes.yml",
        )],
        &[],
        &[],
    );
}

#[test]
fn test_no_duplicate_bodies_requires_active_literals_only_in_full_inventories() {
    use no_mistakes::check_runner::prepared::prepare_test_body_selection;
    use no_mistakes::codebase::ts_source::VisiblePathSnapshot;

    let fixture = "test-no-duplicate-bodies/review/include-scope";
    let missing = c("missing", fixture, ".no-mistakes.yml");
    let root = &missing.1;
    let config = no_mistakes::config::v2::load_v2_config(root, None).unwrap();
    let files = [root.join("spec/lf.test.js")];
    for snapshot in [
        VisiblePathSnapshot::from_paths(root, &files),
        VisiblePathSnapshot::new(root).with_request_paths(root, &files),
    ] {
        let selection = prepare_test_body_selection(root, &config, &snapshot).unwrap();
        assert!(selection.paths.is_empty());
    }
    let partial = no_mistakes::codebase::rules::test_no_duplicate_bodies::check_with_files(
        root, &config, &files,
    )
    .unwrap();
    assert!(partial.is_empty());
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_include_scope",
        &[
            missing,
            c("project", fixture, "project.yml"),
            c("valid", fixture, "valid.yml"),
        ],
        &[],
        &["--include-suppressed"],
    );
    for case in ["missing", "project"] {
        assert_eq!(reports[case]["exitCode"], 2);
    }
    assert_eq!(
        reports["valid"]["report"]["suppressed"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn test_no_duplicate_bodies_checks_a_nested_git_project() {
    use super::super::git_tracked_rule::git;
    let (_, fixture, _) = c(
        "nested",
        "test-no-duplicate-bodies/review/include-scope/nested",
        ".no-mistakes.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let project = root.join("component");
    git(&project, &["init", "-q"]);
    git(&project, &["add", "."]);
    git(
        &project,
        &[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "sample",
        ],
    );
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    let reports = assert_saved_fixture_report(
        "test_no_duplicate_bodies_nested_project",
        &[
            c(
                "sibling",
                "test-no-duplicate-bodies/review/sibling/request",
                "audit-exclude.yml",
            ),
            ("audit", root.to_path_buf(), root.join("audit.yml")),
            ("nested", root.to_path_buf(), root.join(".no-mistakes.yml")),
            ("project", root.to_path_buf(), root.join("project-only.yml")),
        ],
        &[],
        &["--include-suppressed"],
    );
    assert_eq!(reports["sibling"]["report"]["rules"], serde_json::json!([]));
    let audit = &reports["audit"]["report"]["rules"];
    assert_eq!(audit.as_array().unwrap().len(), 1);
    assert_eq!(audit[0]["target"], "absent.test.js");
    for (case, count) in [("nested", 2), ("project", 1)] {
        let report = &reports[case]["report"];
        assert_eq!(report["rules"].as_array().unwrap().len(), count, "{report}");
        assert_eq!(report["advisories"], serde_json::json!([]));
        assert_eq!(report["suppressed"][0]["line"], 5);
        assert_eq!(report["rules"][0]["file"], "component/sample.test.js");
    }
}

#[test]
fn test_no_duplicate_bodies_respects_parent_visibility_of_nested_literals() {
    use super::super::git_tracked_rule::git;
    let (_, fixture, _) = c(
        "nested",
        "test-no-duplicate-bodies/review/include-scope/nested",
        "literal-only.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let project = root.join("component");
    git(&project, &["init", "-q"]);
    git(&project, &["add", "."]);
    git(root, &["init", "-q"]);
    git(root, &["add", "literal-only.yml"]);
    let visible = assert_saved_fixture_report(
        "test_no_duplicate_bodies_visible_checkout",
        &[("visible", root.to_path_buf(), root.join("literal-only.yml"))],
        &[],
        &[],
    );
    assert_eq!(visible["visible"]["exitCode"], 1, "{visible}");
    fs::rename(root.join(".gitignore.fixture"), root.join(".gitignore")).unwrap();
    let ignored = assert_saved_fixture_report(
        "test_no_duplicate_bodies_ignored_checkout",
        &[
            ("literal", root.to_path_buf(), root.join("literal-only.yml")),
            ("project", root.to_path_buf(), root.join("project-only.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(ignored["literal"]["exitCode"], 2, "{ignored}");
    assert_eq!(ignored["project"]["exitCode"], 1, "{ignored}");
}

#[test]
fn test_no_duplicate_bodies_non_git_parent_respects_nested_checkout_visibility() {
    use super::super::git_tracked_rule::git;
    let (_, fixture, _) = c(
        "nested",
        "test-no-duplicate-bodies/review/include-scope/nested",
        "literal-only.yml",
    );
    let saved = super::super::saved_fixture::materialize_path(&fixture);
    let root = saved.path();
    let project = root.join("component");
    fs::rename(
        project.join(".gitignore.file-ignore"),
        project.join(".gitignore"),
    )
    .unwrap();
    git(&project, &["init", "-q"]);
    git(
        &project,
        &[
            "add",
            "-f",
            ".gitignore",
            "placeholder.js",
            "sample.test.js",
        ],
    );

    let run = |config: &str| {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(root)
            .args(["--config", config, "--format", "json"])
            .output()
            .expect("run check");
        (out.status.code().unwrap_or(-1), out.stdout, out.stderr)
    };

    let (code, stdout, _) = run("literal-only.yml");
    assert_eq!(code, 1);
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["rules"][0]["file"], "component/sample.test.js");

    let (code, stdout, _) = run("glob-only.yml");
    assert_eq!(code, 0);
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");

    let (code, stdout, _) = run("project-only.yml");
    assert_eq!(code, 1);
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert!(
        report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["rule"] == "test-no-duplicate-bodies"
                && finding["file"] == "component/sample.test.js"),
        "{report}"
    );

    fs::rename(root.join(".gitignore.fixture"), root.join(".gitignore")).unwrap();

    let (code, _, stderr) = run("literal-only.yml");
    assert_eq!(code, 2);
    assert!(
        String::from_utf8_lossy(&stderr).contains("component/sample.test.js"),
        "{}",
        String::from_utf8_lossy(&stderr)
    );

    let (code, stdout, _) = run("project-only.yml");
    assert_eq!(code, 1);
    let report: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 1, "{report}");
    assert_eq!(report["rules"][0]["file"], "component/sample.test.js");
}
