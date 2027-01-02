fn unresolved_finding(
    site: &no_mistakes_core::codebase::dependencies::graph::ResolvedCallSite,
    file: String,
    uncertain_default: bool,
) -> RuleFinding {
    let line = site.line as usize;
    let callee = &site.source_callee;
    let (detail, message) = if uncertain_default {
        (
            "bound arguments may omit the value or supply undefined",
            format!("per-item callback argument to `{callee}` may run in a default initializer"),
        )
    } else {
        (
            "a possible callback target could not be resolved",
            format!("per-item callback argument to `{callee}` has an unresolved target"),
        )
    };
    RuleFinding {
        rule: super::super::RULE_ID.to_string(),
        causes: vec![FindingCause {
            kind: "unresolved-dispatch",
            file: file.clone(),
            line: Some(line),
            callee: Some(callee.to_string()),
            detail: detail.to_string(),
        }],
        uncovered_lines: Vec::new(),
        file,
        line,
        message,
        import: Some(callee.to_string()),
        target: None,
    }
}
