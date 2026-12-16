use super::*;

fn diagnostic(
    diagram_line: Option<usize>,
    diagram_column: Option<usize>,
) -> MermaidValidationDiagnostic {
    MermaidValidationDiagnostic {
        code: MermaidValidationDiagnosticCode::InvalidSyntax,
        file: "diagram.md".to_string(),
        fence_line: 2,
        diagram_line,
        diagram_column,
        diagram_type: None,
        message: "syntax error".to_string(),
    }
}

#[test]
fn missing_facts_report_a_planning_error_and_partial_locations_render_defensively() {
    let facts = super::super::markdown_facts::MarkdownFactMap::default();
    let error = findings_for_path(
        Path::new("."),
        Path::new("missing.md"),
        &facts,
        &Analyzer::new(),
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("internal analysis-planning error"));

    let line_only = finding(diagnostic(Some(4), None));
    assert!(line_only.message.contains("at diagram line 4:"));
    let no_location = finding(diagnostic(None, Some(7)));
    assert_eq!(no_location.message, "invalid Mermaid diagram: syntax error");
}
