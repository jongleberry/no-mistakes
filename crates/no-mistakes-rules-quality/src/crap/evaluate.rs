use super::{CompiledCrapOptions, LineCoverage, RULE_ID};
use crate::complexity::FileComplexityInput;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::baseline::{BaselineIndex, BaselineSource};
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeMap;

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
    let mut stale = BTreeMap::new();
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
            let score = score_function(&request, function, &mut output);
            let key = (function.file.as_str(), function.name.as_str());
            if request.baseline.get(key.0, key.1).is_some() {
                let candidate = score.map(|score| (function, score));
                stale
                    .entry(key)
                    .and_modify(|best: &mut Option<(&FunctionComplexity, f64)>| {
                        *best = best.zip(candidate).map(|(left, right)| {
                            if left.1 > right.1
                                || (left.1 == right.1 && left.0.start_line <= right.0.start_line)
                            {
                                left
                            } else {
                                right
                            }
                        });
                    })
                    .or_insert(candidate);
            }
        }
    }
    for (function, score) in stale.into_values().flatten() {
        append_stale(&request, function, score, &mut output);
    }
    sorted(output)
}

fn score_function(
    request: &EvaluateRequest<'_>,
    function: &FunctionComplexity,
    output: &mut AnalysisDiagnostics,
) -> Option<f64> {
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
        return None;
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
        None
    } else {
        (!hits.exceeds_score(function.complexity, threshold)).then_some(score)
    }
}

fn append_stale(
    request: &EvaluateRequest<'_>,
    function: &FunctionComplexity,
    score: f64,
    output: &mut AnalysisDiagnostics,
) {
    let threshold = request.options.limits.threshold_for(&function.file);
    let message = format!(
        "stale baseline entry for `{}` in `{}`: CRAP score {score:.2} is within threshold {threshold}; remove the entry",
        function.name, function.file,
    );
    let mut result = finding(function, request.message.unwrap_or(&message));
    result.target = Some("stale-baseline".to_owned());
    let saved = request.baseline.get(&function.file, &function.name);
    if let (Some(BaselineSource::File), Some(file)) = (
        saved.map(|indexed| indexed.source),
        &request.options.limits.baseline_file,
    ) {
        result.file.clone_from(file);
        result.line = 1;
    }
    output.findings.push(result);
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
