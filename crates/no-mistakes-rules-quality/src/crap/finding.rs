use super::RULE_ID;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn finding(function: &FunctionComplexity, message: impl Into<String>) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: function.file.clone(),
        line: function.start_line as usize,
        message: message.into(),
        import: None,
        target: Some(function.name.clone()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

/// Report the configuration problem only if this application would score a function.
pub(super) fn report_missing_input(
    request: &super::EvaluateRequest<'_>,
    disabled: &dyn Fn(&str) -> bool,
    output: &mut no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics,
) -> bool {
    use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
    let paths = &request.options.lcov_files;
    if !request.coverage.no_usable_input
        || (request.coverage.allows_complexity_fallback()
            && request.options.unknown_coverage == super::UnknownCoverage::Complexity)
    {
        return false;
    }
    if request
        .files
        .iter()
        .any(|input| input.functions.iter().any(request.includes) && !disabled(&input.file))
    {
        let tried = if paths.is_empty() {
            "none configured".to_owned()
        } else {
            paths.join(", ")
        };
        let message = format!(
            "no usable LCOV line coverage; run coverage before check and set lcovFiles (paths tried: {tried})"
        );
        let finding = request.options.limits.config.finding(
            RULE_ID,
            ("lcovFiles", 0),
            with_message(request.message, message),
            "unanalyzable".to_owned(),
        );
        output.unanalyzable(request.unanalyzable, finding);
    }
    true
}
