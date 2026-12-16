use super::*;
use tests::*;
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
        scan_dockerfile_source(
            "Dockerfile",
            source,
            &opts,
            Unanalyzable::Advise,
            &mut diagnostics,
        );
        assert!(
            diagnostics.findings.is_empty(),
            "{source}: {:?}",
            diagnostics.findings
        );
        let frontend = diagnostics
            .advisories
            .iter()
            .any(|item| item.message.contains("external frontend"));
        assert_eq!(
            frontend,
            matches!(index, 4 | 7 | 9 | 10),
            "{source}: {:?}",
            diagnostics.advisories
        );
        if index == 7 {
            assert!(diagnostics
                .advisories
                .iter()
                .any(|item| item.line == 1 && item.message.contains("image reference is empty")));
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
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn source_continuations_preserve_inline_hashes_and_skip_continued_comments() {
    use crate::container_image_policy::dockerfile_param::strip_line_continuations;

    let source = "value#suffix\\ \t\n  # comment\n   \n-folded";
    assert_eq!(strip_line_continuations(source), "value#suffix-folded");
    assert_eq!(
        strip_line_continuations("value\\suffix\nunchanged"),
        "value\\suffix\nunchanged"
    );
    assert_eq!(
        strip_line_continuations("value\nunchanged"),
        "value\nunchanged"
    );
    assert_eq!(strip_line_continuations("value\\\nmore\n"), "valuemore\n");
}

#[test]
fn modifier_words_keep_quoted_text_and_report_expansion_limit() {
    use crate::container_image_policy::dockerfile_expand::{
        ArgScope, ExpandError, MAX_EXPANDED_BYTES,
    };
    use crate::container_image_policy::dockerfile_param::expand_param_value;

    let scope = ArgScope::default();
    assert_eq!(
        expand_param_value(
            r#"${UNKNOWN:-'ghcr.io/acme/'"tool\$literal"}"#,
            &scope,
            None
        ),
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
        expand_param_value(
            &format!(r#""{}\$""#, &oversized[..MAX_EXPANDED_BYTES]),
            &scope,
            None
        ),
        Err(ExpandError::BudgetExceeded)
    );
}

#[test]
fn embedded_image_words_distinguish_bad_quotes_and_unresolved_arguments() {
    use crate::container_image_policy::dockerfile_expand::{
        ArgScope, ArgValue, ExpandError, MAX_EXPANDED_BYTES,
    };
    use crate::container_image_policy::dockerfile_param::expand_param_value;

    let mut scope = ArgScope::default();
    scope.insert(
        "BASE".to_owned(),
        ArgValue::Known("x".repeat(MAX_EXPANDED_BYTES)),
    );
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
