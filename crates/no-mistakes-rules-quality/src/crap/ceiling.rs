use super::evaluate::EvaluateRequest;
use super::finding::finding;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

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
        .push(finding(function, with_message(request.message, message)));
}
