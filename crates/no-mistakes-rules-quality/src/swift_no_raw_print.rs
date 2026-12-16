use no_mistakes_rule_kernel::finding::RuleFinding;

pub const RULE_ID: &str = "swift-no-raw-print";

pub const DEFAULT_MESSAGE: &str = "use a logger instead of raw print()";

use std::collections::BTreeSet;

/// Evaluate the original source lines of calls supplied by the Swift frontend.
pub fn evaluate(file: &str, calls: impl Iterator<Item = usize>, message: &str) -> Vec<RuleFinding> {
    let mut seen = BTreeSet::new();
    calls
        .filter(|&line| seen.insert(line))
        .map(|line| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_owned(),
            file: file.to_owned(),
            line,
            message: message.to_owned(),
            import: None,
            target: None,
        })
        .collect()
}

#[cfg(test)]
mod tests;
