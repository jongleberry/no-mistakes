use super::*;
use tests::*;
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
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 2);
    assert!(diagnostics.advisories[0]
        .message
        .contains("expansion exceeded"));
}

#[test]
fn arg_expansion_budget_includes_image_suffixes_and_escaped_characters() {
    use crate::container_image_policy::dockerfile_expand::MAX_EXPANDED_BYTES;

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
        assert!(
            diagnostics.findings.is_empty(),
            "{instruction}: {:?}",
            diagnostics.findings
        );
        assert_eq!(
            diagnostics.advisories.len(),
            1,
            "{instruction}: {:?}",
            diagnostics.advisories
        );
        assert_eq!(diagnostics.advisories[0].line, 2, "{instruction}");
        assert!(
            diagnostics.advisories[0]
                .message
                .contains("expansion exceeded"),
            "{instruction}"
        );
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
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .map(|item| item.line)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(diagnostics.advisories[0].line, 1);
}
