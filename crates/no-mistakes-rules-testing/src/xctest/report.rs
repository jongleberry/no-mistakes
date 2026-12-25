use super::{Gap, Owner};
use no_mistakes_rule_kernel::finding::RuleFinding;

/// The report for a type whose tests were left out because of `gap`.
pub(crate) fn unknown_type(
    rule: &str,
    file: &str,
    owner: &Owner,
    gap: &Gap,
    left_out: &str,
) -> RuleFinding {
    let class = &owner.name;
    let (reason, base) = match gap {
        Gap::Undeclared(base) if base == class => (
            "it is not declared in the files that this rule checks".to_string(),
            base,
        ),
        Gap::Undeclared(base) => (
            format!("its base `{base}` is not declared in the files that this rule checks"),
            base,
        ),
        Gap::Ambiguous(base) => (
            format!("the files that this rule checks declare different types named `{base}`"),
            base,
        ),
    };
    let fix = match gap {
        Gap::Undeclared(_) => format!(
            "Add the file that declares `{base}` to `include`. If it is in another package, review `{class}` by hand and disable this line with a reason."
        ),
        Gap::Ambiguous(_) => format!(
            "Give the types named `{base}` different names, or review `{class}` by hand and disable this line with a reason."
        ),
    };
    RuleFinding {
        rule: rule.to_string(),
        file: file.to_string(),
        line: owner.line,
        message: format!("Cannot tell if `{class}` is an XCTest class: {reason}. {left_out} {fix}"),
        import: None,
        target: Some("unanalyzable".to_string()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
