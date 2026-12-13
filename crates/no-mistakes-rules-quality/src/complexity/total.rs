use super::{EvaluateRequest, FileComplexityInput, RULE_ID};
use no_mistakes_rule_kernel::baseline::BaselineSource;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cmp::Reverse;

pub(super) const FILE_SYMBOL: &str = "<file>";

pub(super) fn check_total(
    request: &EvaluateRequest<'_>,
    input: &FileComplexityInput,
    diagnostics: &mut AnalysisDiagnostics,
) {
    let Some(threshold) = request.options.file_threshold_for(&input.file) else {
        return;
    };
    let total: u64 = input
        .functions
        .iter()
        .map(|f| u64::from(f.complexity))
        .sum();
    let baseline = request.baseline.get(&input.file, FILE_SYMBOL);
    let limit = baseline.map_or(threshold, |b| b.entry.max);
    let mut file = input.file.as_str();
    let mut target = FILE_SYMBOL;
    let mut line = 0;
    let detail = if total > u64::from(limit) {
        let mut functions: Vec<_> = input.functions.iter().collect();
        functions.sort_unstable_by_key(|f| (Reverse(f.complexity), &f.name, f.start_line));
        let top = functions
            .iter()
            .take(3)
            .map(|f| format!("`{}` ({})", f.name, f.complexity))
            .collect::<Vec<_>>()
            .join(", ");
        let kind = if baseline.is_some() {
            "baseline limit"
        } else {
            "fileMax"
        };
        format!("file cyclomatic complexity {total} exceeds {kind} {limit}. Top contributors: {top}. Simplify branching or move independent responsibilities to another file")
    } else if let Some(indexed) = baseline {
        if total > u64::from(threshold) || !(request.in_scope)(file) {
            return;
        }
        target = "stale-baseline";
        if indexed.source == BaselineSource::File {
            file = request.baseline_file.unwrap_or(file);
            line = 1;
        }
        format!("stale baseline entry for `{FILE_SYMBOL}` in `{}`: file complexity {total} is within fileMax {threshold}. Remove the entry from the complexity baseline", input.file)
    } else {
        return;
    };
    let message = match request.custom_message {
        Some(custom) => format!("{custom}: {detail}"),
        None => detail,
    };
    diagnostics.findings.push(RuleFinding {
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message,
        import: None,
        target: Some(target.to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    });
}
