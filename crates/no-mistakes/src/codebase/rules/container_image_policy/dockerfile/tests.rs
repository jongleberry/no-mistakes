use super::super::{tests::compiled, RULE_ID};
use super::{scan_dockerfile_source, AnalysisDiagnostics, Unanalyzable};

fn scan_fixture(file: &str, allowed: &[&str], require_digest: bool) -> AnalysisDiagnostics {
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        file,
        &source,
        &compiled(allowed, require_digest),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    diagnostics
}

#[test]
fn checks_copy_literals_and_defers_unresolved_sources() {
    let diagnostics = scan_fixture("Dockerfile.copy-sources", &["ghcr.io/acme/"], false);
    let lines = |findings: &[no_mistakes_rule_kernel::finding::RuleFinding]| {
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        lines(&diagnostics.findings),
        [4, 6],
        "{:?}",
        diagnostics.findings
    );
    assert_eq!(
        lines(&diagnostics.advisories),
        [5, 9],
        "{:?}",
        diagnostics.advisories
    );
}

#[test]
fn nested_expansion_cannot_approve_another_image() {
    let diagnostics = scan_fixture("Dockerfile.nested", &["ghcr.io/acme/"], false);
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 2);
    assert!(diagnostics.advisories[0]
        .message
        .contains("unresolved build argument"));
}

#[test]
fn reports_external_frontend_even_when_both_images_comply() {
    let diagnostics = scan_fixture("Dockerfile.frontend", &["ghcr.io/acme/"], true);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 1);
    assert!(diagnostics.advisories[0]
        .message
        .contains("external frontend"));

    let diagnostics = scan_fixture("Dockerfile.frontend", &["ghcr.io/acme/base"], true);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 1);
    assert!(diagnostics.findings[0].message.contains("frontend"));
}

#[test]
fn recognizes_active_frontend_forms_and_stops_at_a_comment() {
    let opts = compiled(&["ghcr.io"], false);
    for (source, line) in [
        ("#!custom\n// syntax=ghcr.io/acme/frontend\n", 2),
        (r#"{"syntax":"ghcr.io/acme/frontend"}"#, 1),
        (
            "# escape=\\\n# syntax=ghcr.io/acme/frontend option\nFROM scratch\n",
            2,
        ),
    ] {
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_dockerfile_source(
            "Dockerfile",
            source,
            &opts,
            Unanalyzable::Advise,
            &mut diagnostics,
        );
        assert!(
            diagnostics.findings.is_empty(),
            "{:?}",
            diagnostics.findings
        );
        assert!(
            diagnostics
                .advisories
                .iter()
                .any(|item| item.line == line && item.message.contains("external frontend")),
            "{:?}",
            diagnostics.advisories
        );
    }
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        "# comment\r\n# syntax=external.example/frontend\r\n# escape=`\r\nFROM scratch",
        &opts,
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn docker_hub_repository_prefix_matches_both_official_image_spellings() {
    let allowed = ["docker.io/alpine".into()];
    for reference in ["alpine:3.20", "docker.io/alpine:3.20", "docker.io/library/alpine:3.20", "docker.io/alpine/custom:1"] {
        assert!(super::super::policy::registry_allowed(reference, &allowed), "{reference}");
    }
    assert!(!super::super::policy::registry_allowed("docker.io/alpine-extra:1", &allowed));
}

#[test]
fn expanded_image_findings_are_bounded_per_dockerfile() {
    let image = "a".repeat(40_000);
    let source = format!("ARG IMAGE=registry.example/{image}:1\n{}", "FROM $IMAGE\n".repeat(21));
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &compiled(&["ghcr.io/acme"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    let last = diagnostics.findings.last().expect("the disallowed image must be reported");
    assert_eq!(last.target.as_deref(), Some("unanalyzable"));
    assert!(last.line < 22, "the byte budget must bound retained diagnostics");
    assert!(super::super::policy::diagnostic_bytes(&diagnostics.findings) <= super::super::dockerfile_budget::MAX_DIAGNOSTIC_BYTES);
}

#[test]
fn inactive_and_malformed_frontend_headers_do_not_select_an_image() {
    let opts = compiled(&["ghcr.io"], false);
    let cases = [
        "#!/bin/custom",
        "{invalid",
        "{}",
        r#"{"syntax":42}"#,
        "# check=skip=all\n# SYNTAX=ghcr.io/acme/frontend:1\nFROM scratch\n",
        "# check=skip=all\n# check=error=true\n# syntax=registry.example/frontend:1\nFROM scratch\n",
        "# metadata=release\n# escape=`\nFROM scratch\n",
        "# syntax=   \n# syntax=registry.example/frontend:1\nFROM scratch\n",
        "# syntax=\n# syntax=registry.example/frontend:1\nFROM scratch\n",
        "# check=\x0c\n# syntax=ghcr.io/acme/frontend:1\nFROM scratch\n",
        "#\u{00a0}syntax=ghcr.io/acme/frontend:1\nFROM scratch\n",
    ];
    for (index, source) in cases.into_iter().enumerate() {
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_dockerfile_source("Dockerfile", source, &opts, Unanalyzable::Advise, &mut diagnostics);
        assert!(diagnostics.findings.is_empty(), "{source}: {:?}", diagnostics.findings);
        let frontend = diagnostics.advisories.iter().any(|item| item.message.contains("external frontend"));
        assert_eq!(frontend, matches!(index, 4 | 7 | 9 | 10), "{source}: {:?}", diagnostics.advisories);
        if index == 7 {
            assert!(diagnostics.advisories.iter().any(|item| item.line == 1 && item.message.contains("image reference is empty")));
        }
    }
}

#[test]
fn stage_arguments_do_not_replace_global_defaults_for_later_from_instructions() {
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        "ARG IMAGE=ghcr.io/acme/tool:1\nFROM scratch AS seed\nARG IMAGE=registry.example/tool:1\nFROM $IMAGE AS build\nCOPY --chown=1000:1000 --from=seed /in /out\n",
        &compiled(&["ghcr.io/acme"], false),
        Unanalyzable::Report,
        &mut diagnostics,
    );
    assert!(diagnostics.findings.is_empty(), "{:?}", diagnostics.findings);
}

#[test]
fn source_continuations_preserve_inline_hashes_and_skip_continued_comments() {
    use super::super::dockerfile_param::strip_line_continuations;

    let source = "value#suffix\\ \t\n  # comment\n   \n-folded";
    assert_eq!(strip_line_continuations(source), "value#suffix-folded");
    assert_eq!(strip_line_continuations("value\\suffix\nunchanged"), "value\\suffix\nunchanged");
    assert_eq!(strip_line_continuations("value\nunchanged"), "value\nunchanged");
    assert_eq!(strip_line_continuations("value\\\nmore\n"), "valuemore\n");
}

#[test]
fn modifier_words_keep_quoted_text_and_report_expansion_limit() {
    use super::super::dockerfile_expand::{ArgScope, ExpandError, MAX_EXPANDED_BYTES};
    use super::super::dockerfile_param::expand_param_value;

    let scope = ArgScope::default();
    assert_eq!(
        expand_param_value(r#"${UNKNOWN:-'ghcr.io/acme/'"tool\$literal"}"#, &scope, None),
        Ok("ghcr.io/acme/tool$literal".to_owned())
    );
    assert_eq!(
        expand_param_value("${OUTER:-${INNER:-ghcr.io/acme/tool:1}}", &scope, None),
        Ok("ghcr.io/acme/tool:1".to_owned())
    );
    let oversized = "x".repeat(MAX_EXPANDED_BYTES + 1);
    assert_eq!(
        expand_param_value(&format!("${{UNSET:-'{oversized}'}}"), &scope, None),
        Err(ExpandError::BudgetExceeded)
    );
    assert_eq!(
        expand_param_value(&format!(r#""{}\$""#, &oversized[..MAX_EXPANDED_BYTES]), &scope, None),
        Err(ExpandError::BudgetExceeded)
    );
}

#[test]
fn embedded_image_words_distinguish_bad_quotes_and_unresolved_arguments() {
    use super::super::dockerfile_expand::{ArgScope, ArgValue, ExpandError, MAX_EXPANDED_BYTES};
    use super::super::dockerfile_param::expand_param_value;

    let mut scope = ArgScope::default();
    scope.insert("BASE".to_owned(), ArgValue::Known("x".repeat(MAX_EXPANDED_BYTES)));
    for (source, unknown) in [
        ("registry.example/'tool", "registry.example/'tool"),
        ("registry.example/\"tool", "registry.example/\"tool"),
        ("registry.example/\"$TAG\"", "TAG"),
    ] {
        assert_eq!(
            expand_param_value(source, &scope, None),
            Err(ExpandError::Unresolved(unknown.to_owned())),
        );
    }
    assert_eq!(
        expand_param_value("${BASE}$", &scope, None),
        Err(ExpandError::BudgetExceeded),
    );
    assert_eq!(
        expand_param_value("$BASE$BASE", &scope, None),
        Err(ExpandError::BudgetExceeded),
    );
    assert_eq!(
        expand_param_value("$BASE${BASE}", &scope, None),
        Err(ExpandError::BudgetExceeded),
    );
}

#[test]
fn bounds_expansion_of_a_from_word_with_several_valid_arg_defaults() {
    let segment = "a".repeat(40_000);
    let source = format!("ARG CHUNK={segment}\nFROM ghcr.io/acme/${{CHUNK}}${{CHUNK}}:1\n");
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &compiled(&["ghcr.io/acme"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert!(diagnostics.findings.is_empty());
    assert_eq!(diagnostics.advisories.len(), 1, "{:?}", diagnostics.advisories);
    assert_eq!(diagnostics.advisories[0].line, 2);
    assert!(diagnostics.advisories[0].message.contains("expansion exceeded"));
}

#[test]
fn arg_expansion_budget_includes_image_suffixes_and_escaped_characters() {
    use super::super::dockerfile_expand::MAX_EXPANDED_BYTES;

    let segment = "a".repeat(MAX_EXPANDED_BYTES);
    for instruction in [
        "ARG IMAGE=${BASE}suffix",
        r#"ARG IMAGE="${BASE}\"""#,
        "FROM ${BASE}:1",
    ] {
        let source = format!("ARG BASE={segment}\n{instruction}\nFROM scratch\n");
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_dockerfile_source(
            "Dockerfile",
            &source,
            &compiled(&["ghcr.io/acme"], false),
            Unanalyzable::Advise,
            &mut diagnostics,
        );
        assert!(diagnostics.findings.is_empty(), "{instruction}: {:?}", diagnostics.findings);
        assert_eq!(diagnostics.advisories.len(), 1, "{instruction}: {:?}", diagnostics.advisories);
        assert_eq!(diagnostics.advisories[0].line, 2, "{instruction}");
        assert!(diagnostics.advisories[0].message.contains("expansion exceeded"), "{instruction}");
    }
}

#[test]
fn byte_order_mark_keeps_frontend_and_instruction_line_numbers() {
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        "\u{feff}# syntax=external.example/frontend:1\nFROM external.example/base:1\n",
        &compiled(&["ghcr.io"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert_eq!(diagnostics.findings.iter().map(|item| item.line).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(diagnostics.advisories[0].line, 1);
}

#[test]
fn syntax_error_points_to_the_first_broken_instruction_after_valid_lines() {
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        "FROM scratch\nRUN echo ok\nUNKNOWN fail\n",
        &compiled(&["ghcr.io"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert_eq!(diagnostics.advisories.len(), 1, "{:?}", diagnostics.advisories);
    assert_eq!(diagnostics.advisories[0].line, 3);
    assert!(diagnostics.advisories[0].message.contains("syntax errors"));
}

#[test]
fn oversized_literal_copy_source_reports_a_single_uncertainty() {
    use super::super::dockerfile_expand::MAX_EXPANDED_BYTES;

    let source = format!("FROM scratch\nCOPY --from=example.invalid/{} /in /out\nFROM scratch\n", "a".repeat(MAX_EXPANDED_BYTES));
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &compiled(&["ghcr.io"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert!(diagnostics.findings.is_empty());
    assert_eq!(diagnostics.advisories.len(), 1, "{:?}", diagnostics.advisories);
    assert_eq!(diagnostics.advisories[0].line, 2);
    assert!(diagnostics.advisories[0].message.contains("image decoding exceeded"));
}

#[test]
fn oversized_literal_from_keeps_later_copy_findings() {
    use super::super::dockerfile_expand::MAX_EXPANDED_BYTES;

    let image = "a".repeat(MAX_EXPANDED_BYTES);
    let source = format!("FROM external.example/{image}:1\nCOPY --from=external.example/tool:1 /tool /tool\n");
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source("Dockerfile", &source, &compiled(&["ghcr.io"], false), Unanalyzable::Advise, &mut diagnostics);
    assert_eq!(diagnostics.advisories.len(), 1, "{:?}", diagnostics.advisories);
    assert!(diagnostics.advisories[0].message.contains("`FROM` image expansion exceeded"));
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("external.example/tool:1"));
}

#[test]
fn buildkit_directive_whitespace_controls_frontend_selection() {
    let active = scan_fixture("Dockerfile.frontend-spaced", &["ghcr.io"], true);
    assert_eq!(active.findings.len(), 2, "{:?}", active.findings);
    assert!(active.findings.iter().all(|finding| finding.line == 2));
    assert_eq!(active.advisories.len(), 1, "{:?}", active.advisories);
    assert_eq!(active.advisories[0].line, 2);

    let inactive = scan_fixture("Dockerfile.frontend-comment", &["ghcr.io"], true);
    assert!(inactive.findings.is_empty(), "{:?}", inactive.findings);
    assert!(inactive.advisories.is_empty(), "{:?}", inactive.advisories);
}

#[test]
fn embedded_quotes_resolve_to_the_same_image_as_a_plain_word() {
    let diagnostics = scan_fixture("Dockerfile.from-quotes", &["ghcr.io/acme/tool"], false);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
}

#[test]
fn stage_local_arg_expansion_does_not_interrupt_later_from_checks() {
    let diagnostics = scan_fixture("Dockerfile.stage-args", &["ghcr.io"], false);
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("external.example/image:1")
    );
}

#[test]
fn continued_from_suppression_uses_the_instruction_line() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .canonicalize()
        .unwrap();
    let config = serde_yaml::from_str(
        "rules:\n  - rule: container-image-policy\n    scope: repository\n    include: [Dockerfile.from-continued]\n    options: { allowedRegistries: [ghcr.io], requireDigest: false }\n",
    ).unwrap();
    let findings = super::super::check(&root, &config).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].line, 4);
    assert_eq!(
        findings[0].target.as_deref(),
        Some("external.example/second:1")
    );
}

#[test]
fn overlapping_rule_applications_share_the_dockerfile_parse() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .canonicalize()
        .unwrap();
    let files = [root.join("Dockerfile.from-continued")];
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let sources = SourceStore::new_observed(
        Arc::new(FileInventory::from_paths(&files)),
        Some(Arc::clone(&observer)),
    );
    let config = serde_yaml::from_str(concat!(
        "rules:\n  - rule: container-image-policy\n    scope: repository\n",
        "    options: { allowedRegistries: [external.example], requireDigest: false }\n",
        "  - rule: container-image-policy\n    scope: repository\n",
        "    options: { allowedRegistries: [ghcr.io], requireDigest: false }\n",
    ))
    .unwrap();
    let diagnostics =
        super::super::diagnostics_with_files_and_sources(&root, &config, &files, &sources, true)
            .unwrap();
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 2);
    assert_eq!(diagnostics.findings[1].line, 4);
    let work = observer.snapshot().work;
    assert_eq!(work["dockerfile.requests"], 2);
    assert_eq!(work["dockerfile.parses"], 1);
}

#[test]
fn exhausted_arg_budget_still_checks_later_literal_images() {
    let diagnostics = scan_fixture("Dockerfile.arg-budget", &["ghcr.io/acme"], false);
    let findings: Vec<_> = diagnostics.findings.iter().map(|f| (f.line, f.target.as_deref())).collect();
    assert_eq!(findings, [(17, Some("external.example/base:1")), (18, Some("external.example/tool:1"))]);
    let advisories: Vec<_> = diagnostics.advisories.iter().map(|item| item.line).collect();
    assert_eq!(advisories, [14, 16], "{:?}", diagnostics.advisories);
}

#[test]
fn quoted_modifier_resolves_and_escaped_brace_stays_unresolved() {
    let opts = compiled(&["ghcr.io/acme"], false);
    for (src, exp_adv, exp_tgt) in [
        ("ARG L=\"${M:+'}'}\"\nFROM ${L:-alpine:3.22}\n", &[][..], Some("alpine:3.22")),
        ("ARG L=\"${M:+\\}x}\"\nFROM ghcr.io/acme/a:${L:-s}\n", &[2][..], None),
    ] {
        let mut d = AnalysisDiagnostics::default();
        scan_dockerfile_source("Dockerfile", src, &opts, Unanalyzable::Advise, &mut d);
        let adv: Vec<_> = d.advisories.iter().map(|a| a.line).collect();
        assert_eq!(adv, exp_adv, "{:?}", d.advisories);
        assert_eq!(d.findings.first().and_then(|f| f.target.as_deref()), exp_tgt);
    }
}
