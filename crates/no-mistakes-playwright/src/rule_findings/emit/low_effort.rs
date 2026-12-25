use crate::analysis::types::CoverageReport;
use crate::schema::PLAYWRIGHT_UNIQUE_HTML_IDS;
use crate::selectors::HTML_ID_ATTRIBUTE;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(in crate::rule_findings) fn unanalyzable(
    diagnostics: &mut AnalysisDiagnostics,
    report: &CoverageReport,
    rule: &str,
    policy: Option<Unanalyzable>,
    skip_html_ids: bool,
) {
    let Some(policy) = policy else {
        return;
    };
    for selector in &report.selectors {
        if selector.literal_exact {
            continue;
        }
        if skip_html_ids && selector.attribute == HTML_ID_ATTRIBUTE {
            continue;
        }
        diagnostics.unanalyzable(
            policy,
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: rule.to_string(),
                file: selector.file.clone(),
                line: selector.line,
                message: format!(
                    "selector [{}=\"{}\"] is unanalyzable at effort low; {}",
                    selector.attribute,
                    selector.value,
                    crate::schema::low_effort_rewrite(&selector.attribute)
                ),
                import: None,
                target: Some(format!("{}={}", selector.attribute, selector.value)),
            },
        );
    }
}

pub(in crate::rule_findings) fn unanalyzable_html_ids(
    diagnostics: &mut AnalysisDiagnostics,
    selectors: &[crate::selectors::AppSelector],
    policy: Option<Unanalyzable>,
) {
    let Some(policy) = policy else {
        return;
    };
    for selector in selectors {
        let value = selector.display_value();
        diagnostics.unanalyzable(
            policy,
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: PLAYWRIGHT_UNIQUE_HTML_IDS.to_string(),
                file: no_mistakes_invocation::RepoPath::slash_os_display(&selector.file),
                line: selector.line,
                message: format!(
                    "selector [id=\"{value}\"] is unanalyzable at effort low; {}",
                    crate::schema::low_effort_rewrite(HTML_ID_ATTRIBUTE),
                ),
                import: None,
                target: Some(format!("id={value}")),
            },
        );
    }
}
