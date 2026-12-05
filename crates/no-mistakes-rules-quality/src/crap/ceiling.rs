use super::evaluate::EvaluateRequest;
use super::finding::{finding, prefix_message};
use super::RULE_ID;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;

/// Reports baseline and ceiling entries that do not pair up. A baseline entry with
/// no ceiling lets that function's complexity grow unchecked; a ceiling with no
/// baseline entry is stale.
pub(super) fn append_unpaired(request: &EvaluateRequest<'_>, output: &mut AnalysisDiagnostics) {
    let Some(file) = request.options.max_complexity_file.as_deref() else {
        return;
    };
    // A ceiling file used without a baseline file stands alone; there is nothing to pair.
    if request.options.limits.baseline_file.is_none() || request.baseline.is_empty() {
        return;
    }
    let ceilings = &request.options.complexity_ceilings;
    let unpaired = request
        .baseline
        .entries()
        .map(|indexed| &indexed.entry)
        .filter(|entry| ceilings.get(&entry.file, &entry.symbol).is_none())
        .map(|entry| {
            format!(
                "baseline entry for `{}` in `{}` has no complexity ceiling in `{file}`; add one so its complexity cannot grow unchecked",
                entry.symbol, entry.file
            )
        })
        .chain(
            ceilings
                .entries()
                .map(|indexed| &indexed.entry)
                .filter(|entry| request.baseline.get(&entry.file, &entry.symbol).is_none())
                .map(|entry| {
                    format!(
                        "complexity ceiling for `{}` in `{}` has no baseline entry; remove it",
                        entry.symbol, entry.file
                    )
                }),
        );
    for message in unpaired {
        output.findings.push(RuleFinding {
            rule: RULE_ID.to_owned(),
            file: file.to_owned(),
            line: 1,
            message: prefix_message(request.message, message),
            import: None,
            target: Some("unpaired-ceiling".to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    }
}

/// Fails a function whose complexity rose above its saved ceiling, whatever its coverage.
pub(super) fn check(
    request: &EvaluateRequest<'_>,
    function: &FunctionComplexity,
    output: &mut AnalysisDiagnostics,
) {
    let Some(saved) = request
        .options
        .complexity_ceilings
        .get(&function.file, &function.name)
        .map(|indexed| indexed.entry.max)
        .filter(|saved| function.complexity > *saved)
    else {
        return;
    };
    let message = format!(
        "function `{}` has complexity {}, above its saved complexity ceiling {saved}; simplify branching or split it",
        function.name, function.complexity,
    );
    output
        .findings
        .push(finding(function, request.message.unwrap_or(&message)));
}
