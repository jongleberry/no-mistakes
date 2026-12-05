use super::RULE_ID;
use no_mistakes_metrics::FunctionComplexity;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn prefix_message(custom: Option<&str>, detail: String) -> String {
    match custom {
        Some(prefix) => format!("{prefix}: {detail}"),
        None => detail,
    }
}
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
