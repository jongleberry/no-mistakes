use super::{CompiledCrapOptions, LineCoverage, RULE_ID};
use crate::complexity::FileComplexityInput;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::baseline::{BaselineIndex, BaselineSource};
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub struct EvaluateRequest<'a> {
    pub files: &'a [FileComplexityInput],
    pub coverage: &'a LineCoverage,
    pub options: &'a CompiledCrapOptions,
    pub baseline: &'a BaselineIndex,
    pub unanalyzable: Unanalyzable,
    pub message: Option<&'a str>,
    pub includes: &'a dyn Fn(&FunctionComplexity) -> bool,
}

pub fn evaluate(request: EvaluateRequest<'_>) -> AnalysisDiagnostics {
    let mut output = AnalysisDiagnostics::default();
    for input in request.files {
        if let Some(mut failure) = input.unanalyzable.clone() {
            failure.rule = RULE_ID.to_owned();
            if let Some(message) = request.message {
                failure.message = message.to_owned();
            }
            output.unanalyzable(request.unanalyzable, failure);
            continue;
        }
        for function in input
            .functions
            .iter()
            .filter(|function| (request.includes)(function))
        {
            score_function(&request, function, &mut output);
        }
    }
    sorted(output)
}

fn score_function(
    request: &EvaluateRequest<'_>,
    function: &FunctionComplexity,
    output: &mut AnalysisDiagnostics,
) {
    let Some(hits) =
        request
            .coverage
            .line_hits(&function.file, function.start_line, function.end_line)
    else {
        let message = format!(
            "function `{}` has no usable LCOV line coverage in its source span",
            function.name
        );
        output.unanalyzable(
            request.unanalyzable,
            finding(function, request.message.unwrap_or(&message)),
        );
        return;
    };
    let fraction = hits.fraction();
    let complexity = f64::from(function.complexity);
    let score = complexity * complexity * (1.0 - fraction).powi(3) + complexity;
    let threshold = request.options.limits.threshold_for(&function.file);
    let saved = request.baseline.get(&function.file, &function.name);
    let limit = saved.map_or(threshold, |indexed| indexed.entry.max);
    if hits.exceeds_score(function.complexity, limit) {
        let message = format!(
            "function `{}` has CRAP score {score:.2} (complexity {}, {:.1}% line coverage), above limit {limit}; add tests or simplify branching",
            function.name, function.complexity, fraction * 100.0,
        );
        output
            .findings
            .push(finding(function, request.message.unwrap_or(&message)));
    } else if let Some(indexed) =
        saved.filter(|_| !hits.exceeds_score(function.complexity, threshold))
    {
        let message = format!(
            "stale baseline entry for `{}` in `{}`: CRAP score {score:.2} is within threshold {threshold}; remove the entry",
            function.name, function.file,
        );
        let mut result = finding(function, request.message.unwrap_or(&message));
        result.target = Some("stale-baseline".to_owned());
        if let (BaselineSource::File, Some(file)) =
            (indexed.source, &request.options.limits.baseline_file)
        {
            result.file.clone_from(file);
            result.line = 1;
        }
        output.findings.push(result);
    }
}

fn finding(function: &FunctionComplexity, message: &str) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_owned(),
        file: function.file.clone(),
        line: function.start_line as usize,
        message: message.to_owned(),
        import: None,
        target: Some(function.name.clone()),
        causes: Vec::new(),
    }
}
