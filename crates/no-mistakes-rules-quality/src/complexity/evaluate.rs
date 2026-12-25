use super::options::{CompiledComplexityOptions, RULE_ID};
use super::total::check_total;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::baseline::BaselineIndex;
use no_mistakes_rule_kernel::file_diagnostics::{sorted, AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

/// Prepared per-file complexity facts or unanalyzable diagnostic for rule evaluation.
#[derive(Debug, Clone)]
pub struct FileComplexityInput {
    pub file: String,
    pub functions: Vec<FunctionComplexity>,
    pub unanalyzable: Vec<RuleFinding>,
}

pub struct EvaluateRequest<'a> {
    pub files: &'a [FileComplexityInput],
    pub options: &'a CompiledComplexityOptions,
    pub baseline: &'a BaselineIndex,
    pub file_totals: Option<&'a BaselineIndex>,
    pub baseline_file: Option<&'a str>,
    pub unanalyzable_policy: Unanalyzable,
    pub custom_message: Option<&'a str>,
    pub in_scope: &'a (dyn Fn(&str) -> bool + Sync),
}

/// Evaluates prepared per-function complexity facts against thresholds and baseline ratchets.
///
/// Stale-entry tightening only checks baseline entries whose `file` was successfully analyzed in
/// `request.files` (and passes `request.in_scope`), so partial/changed-file runs and unanalyzable
/// files never produce false-positive "function no longer exists" findings. Deleted files are
/// therefore not flagged by partial or absent-file runs.
pub fn evaluate(request: EvaluateRequest<'_>) -> AnalysisDiagnostics {
    evaluate_with_disabled_files(request, &|_| false)
}

/// `disabled` tells whether a comment in the file turns this rule off.
pub fn evaluate_with_disabled_files(
    request: EvaluateRequest<'_>,
    disabled: &dyn Fn(&str) -> bool,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut analyzed_files = BTreeSet::new();
    let mut observed: BTreeMap<(&str, &str), (u32, u32)> = BTreeMap::new();

    for input in request.files {
        if input.unanalyzable.is_empty() {
            check_total(&request, input, disabled, &mut diagnostics);
            analyzed_files.insert(input.file.as_str());
        }
        for mut unanalyzable in input.unanalyzable.iter().cloned() {
            if let Some(message) = request.custom_message {
                unanalyzable.message = format!("{message}: {}", unanalyzable.message);
            }
            diagnostics.unanalyzable(request.unanalyzable_policy, unanalyzable);
        }
        let threshold = request.options.threshold_for(&input.file);
        for func in &input.functions {
            observed
                .entry((input.file.as_str(), func.name.as_str()))
                .and_modify(|(max_c, first_line)| {
                    *max_c = (*max_c).max(func.complexity);
                    *first_line = (*first_line).min(func.start_line);
                })
                .or_insert((func.complexity, func.start_line));

            if let Some(indexed) = request.baseline.get(&input.file, &func.name) {
                if func.complexity > indexed.entry.max {
                    diagnostics.findings.push(complexity_finding(
                        &input.file,
                        func.start_line,
                        &func.name,
                        request.custom_message.map(str::to_owned).unwrap_or_else(|| {
                            format!(
                                "function `{}` has cyclomatic complexity {} which exceeds baseline limit {} (threshold {}); split into smaller helpers or simplify branching",
                                func.name, func.complexity, indexed.entry.max, threshold
                            )
                        }),
                    ));
                }
            } else if func.complexity > threshold {
                diagnostics.findings.push(complexity_finding(
                    &input.file,
                    func.start_line,
                    &func.name,
                    request.custom_message.map(str::to_owned).unwrap_or_else(|| {
                        format!(
                            "function `{}` has cyclomatic complexity {} which exceeds threshold {}; split into smaller helpers or simplify branching",
                            func.name, func.complexity, threshold
                        )
                    }),
                ));
            }
        }
    }

    append_stale_baseline_findings(
        &request,
        &analyzed_files,
        &observed,
        disabled,
        &mut diagnostics,
    );
    sorted(diagnostics)
}

fn append_stale_baseline_findings(
    request: &EvaluateRequest<'_>,
    analyzed_files: &BTreeSet<&str>,
    observed: &BTreeMap<(&str, &str), (u32, u32)>,
    disabled: &dyn Fn(&str) -> bool,
    diagnostics: &mut AnalysisDiagnostics,
) {
    for indexed in request.baseline.entries() {
        let entry = &indexed.entry;
        if !analyzed_files.contains(entry.file.as_str()) || !(request.in_scope)(&entry.file) {
            continue;
        }
        let threshold = request.options.threshold_for(&entry.file);
        let stale = request.options.stale_entry(indexed, request.baseline_file);
        let (kind, removal) = match stale.kind {
            "baseline" => ("baseline", "it from the complexity baseline"),
            kind => (kind, "the entry"),
        };
        let detail = match observed.get(&(entry.file.as_str(), entry.symbol.as_str())) {
            None => Some(format!(
                "stale {kind} entry for `{}` in `{}`: function no longer exists; remove {removal}",
                entry.symbol, entry.file
            )),
            Some((complexity, _)) if *complexity <= threshold => Some(format!(
                "stale {kind} entry for `{}` in `{}`: cyclomatic complexity {} is already within threshold {}; remove {removal}",
                entry.symbol, entry.file, complexity, threshold
            )),
            Some(_) => None,
        };
        if let Some(default_message) = detail {
            let message = match request.custom_message {
                Some(custom) => format!("{custom}: {default_message}"),
                None => default_message,
            };
            let stale = stale.unless_disabled(&entry.file, disabled);
            diagnostics.findings.push(RuleFinding {
                rule: RULE_ID.to_string(),
                file: stale.file,
                line: stale.line,
                message,
                import: None,
                target: Some("stale-baseline".to_string()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            });
        }
    }
}

fn complexity_finding(file: &str, line: u32, name: &str, message: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: line as usize,
        message,
        import: None,
        target: Some(name.to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
