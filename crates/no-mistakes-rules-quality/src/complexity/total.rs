use super::{EvaluateRequest, FileComplexityInput, RULE_ID};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cmp::Reverse;

pub(super) const FILE_SYMBOL: &str = "<file>";

pub(super) fn check_total(
    request: &EvaluateRequest<'_>,
    input: &FileComplexityInput,
    disabled: &dyn Fn(&str) -> bool,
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
    let baseline = request
        .file_totals
        .and_then(|index| index.get(&input.file, FILE_SYMBOL));
    let limit = baseline.map_or(threshold, |b| b.entry.max);
    let mut file = input.file.clone();
    let mut target = FILE_SYMBOL;
    let mut line = 0;
    let detail = if total <= u64::from(threshold) {
        let Some(row) = baseline.filter(|_| (request.in_scope)(&file)) else {
            return;
        };
        target = "stale-baseline";
        let stale = request
            .options
            .stale_row("fileTotals", row, request.baseline_file)
            .unless_disabled(&input.file, disabled);
        (file, line) = (stale.file, stale.line);
        format!("stale baseline entry for file `{}`: file complexity {total} is within fileMax {threshold}. Remove the entry from the complexity baseline", input.file)
    } else if total > u64::from(limit) {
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
    } else {
        return;
    };
    let message = with_message(request.custom_message, detail);
    diagnostics.findings.push(RuleFinding {
        rule: RULE_ID.to_string(),
        file,
        line,
        message,
        import: None,
        target: Some(target.to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    });
}
