use super::coverage::LineHits;
use super::finding::finding;
use super::{CompiledCrapOptions, CrapScope, LineCoverage, UnknownCoverage, RULE_ID};
use crate::complexity::FileComplexityInput;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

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
    evaluate_with_diagnostic_filter(request, |_| true, |_| false)
}

/// Filters source diagnostics without treating partially analyzed files as complete.
/// `disabled` tells whether a comment in the file turns this rule off.
pub fn evaluate_with_diagnostic_filter(
    request: EvaluateRequest<'_>,
    includes_diagnostic: impl Fn(&RuleFinding) -> bool,
    disabled: impl Fn(&str) -> bool,
) -> AnalysisDiagnostics {
    let mut output = AnalysisDiagnostics::default();
    let missing_input = super::finding::report_missing_input(&request, &disabled, &mut output);
    let mut stale = BTreeMap::new();
    let mut analyzed: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for input in request.files {
        if input.unanalyzable.is_empty() {
            let names = analyzed.entry(input.file.as_str()).or_default();
            names.extend(input.functions.iter().map(|f| f.name.as_str()));
        }
        for mut failure in input
            .unanalyzable
            .iter()
            .filter(|failure| includes_diagnostic(failure))
            .cloned()
        {
            failure.rule = RULE_ID.to_owned();
            failure.message = with_message(request.message, failure.message);
            output.unanalyzable(request.unanalyzable, failure);
        }
        for function in &input.functions {
            let key = (function.file.as_str(), function.name.as_str());
            let saved = request
                .baseline
                .get(key.0, key.1)
                .map(|indexed| indexed.entry.max);
            if !(request.includes)(function) {
                if saved.is_some() && input.unanalyzable.is_empty() {
                    stale.insert(key, None);
                }
                continue;
            }
            super::ceiling::check(&request, function, &mut output);
            if missing_input {
                continue;
            }
            let score = score_function(&request, function, saved, &mut output);
            if saved.is_some() && input.unanalyzable.is_empty() {
                let candidate = score.map(|score| (function, score));
                let best = stale.entry(key).or_insert(candidate);
                *best = best.zip(candidate).map(
                    |(left, right)| {
                        if left.1 >= right.1 {
                            left
                        } else {
                            right
                        }
                    },
                );
            }
        }
    }
    for (function, score) in stale.into_values().flatten() {
        append_stale(&request, function, score, &disabled, &mut output);
    }
    if !matches!(request.options.scope, CrapScope::Diff { .. }) {
        append_missing(&request, &analyzed, &disabled, &mut output);
    }
    sorted(output)
}
fn append_missing(
    request: &EvaluateRequest<'_>,
    analyzed: &BTreeMap<&str, BTreeSet<&str>>,
    disabled: &dyn Fn(&str) -> bool,
    output: &mut AnalysisDiagnostics,
) {
    for indexed in request.baseline.entries() {
        let entry = &indexed.entry;
        if !analyzed
            .get(entry.file.as_str())
            .is_some_and(|names| !names.contains(entry.symbol.as_str()))
        {
            continue;
        }
        let limits = &request.options.limits;
        let stale = limits
            .stale_entry(indexed, limits.baseline_file.as_deref())
            .unless_disabled(&entry.file, disabled);
        let message = format!(
            "stale {} entry for `{}` in `{}`: function no longer exists; remove the entry",
            stale.kind, entry.symbol, entry.file,
        );
        output.findings.push(RuleFinding {
            rule: RULE_ID.to_owned(),
            file: stale.file,
            line: stale.line,
            message: with_message(request.message, message),
            import: None,
            target: Some("stale-baseline".to_owned()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        });
    }
}
fn score_function(
    request: &EvaluateRequest<'_>,
    function: &FunctionComplexity,
    saved: Option<u32>,
    output: &mut AnalysisDiagnostics,
) -> Option<f64> {
    let declaration = function.start_line < function.end_line
        && (function.file.ends_with(".py") || function.file.ends_with(".rb"))
        && !function.name.contains("<closure>")
        && !function.name.contains("<lambda>");
    let start = function.start_line + u32::from(declaration);
    let known = request
        .coverage
        .line_hits(&function.file, start, function.end_line);
    let known_coverage = known.is_some();
    let Some(hits) = known.or_else(|| {
        (request.options.unknown_coverage == UnknownCoverage::Complexity
            && !request.coverage.is_unusable(&function.file)
            && !request.coverage.has_record(&function.file))
        .then(LineHits::assumed_covered)
    }) else {
        let message = format!(
            "function `{}` has no usable LCOV line coverage in its source span",
            function.name
        );
        output.unanalyzable(
            request.unanalyzable,
            finding(function, with_message(request.message, message)),
        );
        return None;
    };
    let fraction = hits.fraction();
    let coverage = if known_coverage {
        format!("{:.1}% line coverage", fraction * 100.0)
    } else {
        "unknown line coverage scored as covered".to_owned()
    };
    let complexity = f64::from(function.complexity);
    let score = complexity * complexity * (1.0 - fraction).powi(3) + complexity;
    let threshold = request.options.limits.threshold_for(&function.file);
    let limit = saved.unwrap_or(threshold);
    if hits.exceeds_score(function.complexity, limit) {
        let message = format!(
            "function `{}` has CRAP score {score:.2} (complexity {}, {coverage}), above limit {limit}; add tests or simplify branching",
            function.name, function.complexity,
        );
        output
            .findings
            .push(finding(function, with_message(request.message, message)));
        None
    } else {
        // An assumed score is no evidence that a saved exception is stale.
        (known_coverage && !hits.exceeds_score(function.complexity, threshold)).then_some(score)
    }
}
fn append_stale(
    request: &EvaluateRequest<'_>,
    function: &FunctionComplexity,
    score: f64,
    disabled: &dyn Fn(&str) -> bool,
    output: &mut AnalysisDiagnostics,
) {
    let Some(saved) = request.baseline.get(&function.file, &function.name) else {
        return;
    };
    let threshold = request.options.limits.threshold_for(&function.file);
    let limits = &request.options.limits;
    let stale = limits
        .stale_entry(saved, limits.baseline_file.as_deref())
        .unless_disabled(&function.file, disabled);
    let message = format!(
        "stale {} entry for `{}` in `{}`: CRAP score {score:.2} is within threshold {threshold}; remove the entry",
        stale.kind, function.name, function.file,
    );
    let mut result = finding(function, with_message(request.message, message));
    result.target = Some("stale-baseline".to_owned());
    (result.file, result.line) = (stale.file, stale.line);
    output.findings.push(result);
}
