use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn duplication_json_matches_snapshot() {
    let root = rules_path("duplication", "fixture", "project");
    let gapped = rules_path("duplication", "fixture", "gapped");
    let result = assert_saved_fixture_report(
        "duplication",
        &[
            ("project", root.clone(), root.join(".no-mistakes.yml")),
            ("folder", root.clone(), root.join("folder.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
            ("over_ceiling", root.clone(), root.join("over-ceiling.yml")),
            (
                "over_ceiling_exception",
                root.clone(),
                root.join("over-ceiling-exception.yml"),
            ),
            ("gapped", gapped.clone(), gapped.join(".no-mistakes.yml")),
            ("strict", gapped.clone(), gapped.join("strict.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(result["folder"]["exitCode"], 0);
    assert_eq!(result["baseline"]["exitCode"], 0);
    assert_eq!(result["strict"]["exitCode"], 1);
    assert_eq!(result["gapped"]["exitCode"], 1);
    // The clone outgrew its row, so the row still belongs to it and is not stale.
    for case in ["over_ceiling", "over_ceiling_exception"] {
        let findings = result[case]["report"]["rules"].as_array().unwrap();
        let rules: Vec<_> = findings.iter().map(|finding| &finding["rule"]).collect();
        assert_eq!(rules, ["duplication"], "{case}");
    }
    let strict = result["strict"]["report"]["rules"].as_array().unwrap();
    assert!(strict
        .iter()
        .all(|finding| finding["message"].as_str().unwrap().contains("100.0%")));
    let findings = result["project"]["report"]["rules"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding["rule"] == "duplication"));
}

#[test]
fn duplication_suppression_json_matches_snapshot() {
    let root = rules_path("duplication", "fixture", "suppression");
    let result = assert_saved_fixture_report(
        "duplication_suppression",
        &[
            ("audit", root.clone(), root.join(".no-mistakes.yml")),
            ("line", root.clone(), root.join("line.yml")),
        ],
        &[],
        &["--include-suppressed"],
    );
    let report = &result["audit"]["report"];
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["rule"], "unused-disable-directive");
    assert_eq!(findings[0]["file"], "src/unused.ts");
    let suppressed = report["suppressed"].as_array().unwrap();
    assert_eq!(suppressed.len(), 1);
    assert_eq!(suppressed[0]["rule"], "duplication");
    assert_eq!(suppressed[0]["file"], "src/a-visible.ts");
    assert_eq!(suppressed[0]["sourceFile"], "src/z-suppressed.ts");

    let line_report = &result["line"]["report"];
    assert!(line_report["rules"].as_array().unwrap().is_empty());
    let line_suppressed = line_report["suppressed"].as_array().unwrap();
    assert_eq!(line_suppressed.len(), 2);
    let kinds = line_suppressed
        .iter()
        .map(|finding| finding["directive"]["kind"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(kinds, ["line", "nextLine"].into_iter().collect());
}

#[test]
fn duplication_languages_json_matches_snapshot() {
    let base = rules_path("duplication", "fixture", "languages");
    let languages = [
        "rust", "go", "java", "kotlin", "csharp", "swift", "dart", "ruby", "php", "elixir", "bash",
        "python",
    ];
    let mut cases: Vec<(&str, std::path::PathBuf, std::path::PathBuf)> = languages
        .iter()
        .map(|lang| {
            (
                *lang,
                base.join(lang),
                base.join(lang).join(".no-mistakes.yml"),
            )
        })
        .collect();
    cases.push((
        "rust_unanalyzable",
        base.join("rust"),
        base.join("rust/unanalyzable.yml"),
    ));
    cases.push((
        "ruby_unanalyzable",
        base.join("ruby"),
        base.join("ruby/unanalyzable.yml"),
    ));
    cases.push((
        "mixed",
        base.join("mixed"),
        base.join("mixed/.no-mistakes.yml"),
    ));
    let result = assert_saved_fixture_report("duplication_languages", &cases, &[], &[]);

    for lang in languages {
        assert_eq!(result[lang]["exitCode"], 1, "{lang}: {:#}", result[lang]);
        let findings = result[lang]["report"]["rules"].as_array().unwrap();
        assert!(
            findings.iter().any(|f| {
                let file = f["file"].as_str().unwrap().to_ascii_lowercase();
                let msg = f["message"].as_str().unwrap().to_ascii_lowercase();
                (file.contains("clone") && msg.contains("original"))
                    || (file.contains("original") && msg.contains("clone"))
            }),
            "{lang} should detect exact clone: {findings:#?}"
        );
        assert!(
            findings.iter().any(|f| {
                let file = f["file"].as_str().unwrap().to_ascii_lowercase();
                let msg = f["message"].as_str().unwrap().to_ascii_lowercase();
                file.contains("renamed") || msg.contains("renamed")
            }),
            "{lang} should detect renamed-identifier clone: {findings:#?}"
        );
        assert!(
            findings.iter().all(|f| {
                let file = f["file"].as_str().unwrap().to_ascii_lowercase();
                let msg = f["message"].as_str().unwrap().to_ascii_lowercase();
                !file.contains("different") && !msg.contains("different")
            }),
            "{lang} should not flag member/literal counterexamples: {findings:#?}"
        );
    }
    assert_eq!(result["mixed"]["exitCode"], 0, "{:#}", result["mixed"]);
    assert!(result["mixed"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    for key in ["rust_unanalyzable", "ruby_unanalyzable"] {
        let findings = result[key]["report"]["rules"].as_array().unwrap();
        assert!(
            findings
                .iter()
                .any(|f| f["file"].as_str().unwrap().contains("broken/invalid")),
            "{key} should report unparseable file: {findings:#?}"
        );
    }
}

#[test]
fn duplication_languages_suppression_json_matches_snapshot() {
    let base = rules_path("duplication", "fixture", "languages");
    let result = assert_saved_fixture_report(
        "duplication_languages_suppression",
        &[
            ("rust", base.join("rust"), base.join("rust/suppression.yml")),
            ("ruby", base.join("ruby"), base.join("ruby/suppression.yml")),
            ("php", base.join("php"), base.join("php/suppression.yml")),
        ],
        &[],
        &["--include-suppressed"],
    );
    for key in ["rust", "ruby", "php"] {
        assert_eq!(result[key]["exitCode"], 0, "{key}: {:#}", result[key]);
        assert!(result[key]["report"]["rules"]
            .as_array()
            .unwrap()
            .is_empty());
        let suppressed = result[key]["report"]["suppressed"].as_array().unwrap();
        assert_eq!(suppressed.len(), 1, "{key}: {suppressed:#?}");
        assert_eq!(suppressed[0]["rule"], "duplication");
    }
}

#[test]
fn duplication_followups_json_matches_snapshot() {
    let root = rules_path("duplication", "fixture", "followups");
    let case = |name: &str| {
        (
            name.to_owned(),
            root.clone(),
            root.join(format!("{name}.yml")),
        )
    };
    let cases = ["crate-root", "rust-block", "ruby-hash", "bash-heredoc"].map(case);
    let cases = cases
        .iter()
        .map(|(name, root, config)| (name.as_str(), root.clone(), config.clone()))
        .collect::<Vec<_>>();
    let result = assert_saved_fixture_report(
        "duplication_followups",
        &cases,
        &[],
        &["--include-suppressed"],
    );
    let messages = |key: &str| -> String {
        result[key]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["message"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let suppressed = |key: &str| {
        result[key]["report"]["suppressed"]
            .as_array()
            .unwrap()
            .len()
    };

    // `$crate` is the defining crate, so it never matches a named module root.
    assert!(messages("crate-root").contains("b_renamed_metavariables.rs:1–10 (65 "));
    assert!(!messages("crate-root").contains("c_named_root.rs:1–10"));
    // Ordinary block comments suppress; doc comments and strings do not.
    assert_eq!(suppressed("rust-block"), 3);
    assert!(messages("rust-block").contains("d_doc_block.rs"));
    assert!(messages("rust-block").contains("f_string_literal.rs"));
    // A hash inside a string or heredoc is not a comment.
    assert_eq!(suppressed("ruby-hash"), 1);
    assert!(messages("ruby-hash").contains("d_string_hash.rb"));
    assert_eq!(suppressed("bash-heredoc"), 0);
    assert!(messages("bash-heredoc").contains("b_heredoc.sh:1–12"));
}

#[test]
fn rust_declarations_and_overlaps_leave_disjoint_logic_matches() {
    let root = rules_path("duplication", "fixture", "rust-items");
    let result = assert_saved_fixture_report(
        "duplication_rust_items",
        &[("rust", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = result["rust"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["file"], "src/logic.rs");
}

#[test]
fn bash_command_boundaries_match_snapshot() {
    let root = rules_path("duplication", "fixture", "followups");
    let result = assert_saved_fixture_report(
        "duplication_bash_boundaries",
        &[("bash", root.clone(), root.join("bash-boundaries.yml"))],
        &[],
        &["--include-suppressed"],
    );
    let rules = result["bash"]["report"]["rules"].as_array().unwrap();
    let messages = rules
        .iter()
        .map(|finding| finding["message"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(messages.contains("b_comment.sh"));
    assert!(messages.contains("c_semicolon.sh"));
    assert!(messages.contains("b_continued.sh"));
    assert!(messages.contains("after-dot/b_semicolon.sh:1–4 (17 matching tokens"));
    assert!(!messages.contains("split/d_arguments.sh"));
}

#[test]
fn duplication_groups_and_generated_headers() {
    let root = rules_path("duplication", "fixture", "copies");
    let result = assert_saved_fixture_report(
        "duplication_groups",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("include", root.clone(), root.join("include.yml")),
            ("baseline", root.clone(), root.join("baseline.yml")),
            ("ceiling", root.clone(), root.join("ceiling.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(result["baseline"]["exitCode"], 0);
    for case in ["default", "include", "ceiling"] {
        let findings = result[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{case}: {findings:?}");
        let message = findings[0]["message"].as_str().unwrap();
        assert!(message.contains("b.go:3–11"));
        for generated in ["c.go:4–12", "d.go:4–12"] {
            assert_eq!(message.contains(generated), case != "default");
        }
    }
}

#[test]
fn duplication_keeps_tokens_for_vitest_setup_files() {
    let root = rules_path("duplication", "fixture", "runner-setup");
    let result = assert_saved_fixture_report(
        "duplication_runner_setup",
        &[("setup", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(result["setup"]["exitCode"], 0);
}

#[test]
fn duplication_whole_test_overlap_matches_snapshot() {
    let root = rules_path("duplication", "fixture", "duplicate-test-bodies");
    let result = assert_saved_fixture_report(
        "duplication_whole_test_overlap",
        &[
            ("both", root.clone(), root.join("both.yml")),
            ("mixed", root.clone(), root.join("mixed.yml")),
            ("advisory", root.clone(), root.join("advisory.yml")),
            ("ratchet", root.clone(), root.join("ratchet.yml")),
            ("php", root.clone(), root.join("php.yml")),
            ("rust", root.clone(), root.join("rust.yml")),
            (
                "duplication_only",
                root.clone(),
                root.join("duplication-only.yml"),
            ),
            ("described", root.clone(), root.join("described.yml")),
            ("shared_setup", root.clone(), root.join("shared-setup.yml")),
            ("suppressed", root.clone(), root.join("suppressed.yml")),
            ("kept", root.clone(), root.join("kept.yml")),
            ("python", root.clone(), root.join("python.yml")),
        ],
        &[],
        &[],
    );
    let rules_for = |case: &str| -> Vec<&str> {
        let mut rules: Vec<&str> = result[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["rule"].as_str().unwrap())
            .collect();
        rules.sort_unstable();
        rules
    };
    assert_eq!(
        result["advisory"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let ratchet = &result["ratchet"]["report"]["baselineRatchet"];
    assert_eq!(
        ratchet["baselined"][0]["kind"],
        "advisory:test-no-duplicate-bodies"
    );
    assert_eq!(ratchet["new"][0]["kind"], "advisory:duplication");
    assert_eq!(rules_for("mixed"), ["duplication"]);
    assert_eq!(result["mixed"]["exitCode"], 1);
    assert_eq!(
        rules_for("php"),
        ["duplication", "test-no-duplicate-bodies"]
    );
    assert_eq!(rules_for("rust"), ["test-no-duplicate-bodies"]);
    assert_eq!(rules_for("both"), ["test-no-duplicate-bodies"]);
    assert_eq!(rules_for("duplication_only"), ["duplication"]);
    assert_eq!(rules_for("described"), ["test-no-duplicate-bodies"]);
    assert_eq!(
        rules_for("shared_setup"),
        ["duplication", "test-no-duplicate-bodies"]
    );
    assert_eq!(rules_for("suppressed"), ["duplication"]);
    assert_eq!(
        rules_for("kept"),
        [
            "duplication",
            "duplication",
            "duplication",
            "test-no-duplicate-bodies",
            "test-no-duplicate-bodies",
        ]
    );
    assert_eq!(rules_for("python"), ["test-no-duplicate-bodies"]);
}

#[test]
fn duplication_imports_split_token_stream() {
    let root = rules_path("duplication", "fixture", "imports");
    let result = assert_saved_fixture_report(
        "duplication_imports",
        &[
            ("headers", root.clone(), root.join(".no-mistakes.yml")),
            ("body", root.clone(), root.join("body.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(result["headers"]["exitCode"], 0);
    assert!(result["headers"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    let body = result["body"]["report"]["rules"].as_array().unwrap();
    assert_eq!(body.len(), 3);
    assert!(body
        .iter()
        .any(|r| r["file"] == "body/a.go" && r["line"] == 5));
    assert!(body
        .iter()
        .any(|r| r["file"] == "body/FileScopedA.cs" && r["line"] == 3));
    assert!(body
        .iter()
        .any(|r| r["file"] == "body/BlockA.cs" && r["line"] == 2));
}
