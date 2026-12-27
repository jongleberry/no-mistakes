use super::{
    unconfirmed_tests, AnalysisDiagnostics, CoverageReport, RuleFinding, Unanalyzable,
    PLAYWRIGHT_COVERAGE,
};
pub(super) fn coverage(
    report: &CoverageReport,
    uncertainty: (&mut AnalysisDiagnostics, Unanalyzable),
    findings: &mut Vec<RuleFinding>,
) {
    let mut reported = false;
    for route in report.routes.iter().filter(|route| !route.covered) {
        let mut finding = RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: PLAYWRIGHT_COVERAGE.to_string(),
            file: route.file.clone(),
            line: 1,
            message: if route.possible_tests.is_empty() {
                format!(
                    "Next.js route `{}` is not covered by a Playwright navigation assertion",
                    route.route
                )
            } else {
                unconfirmed_tests(format!("route `{}`", route.route), &route.possible_tests)
            },
            import: None,
            target: Some(route.route.clone()),
        };
        if let Some((file, line)) = &route.unresolved_mount {
            if !reported {
                finding.file.clone_from(file);
                finding.line = *line as usize;
                finding.target = Some("basePath".into());
                finding.message = crate::analysis::mount_warnings::MESSAGE.into();
                uncertainty.0.unanalyzable(uncertainty.1, finding);
                reported = true;
            }
        } else if let Some(message) = route.uncertainty_message() {
            finding.message = message;
            uncertainty.0.unanalyzable(uncertainty.1, finding);
        } else {
            findings.push(finding);
        }
    }
}
