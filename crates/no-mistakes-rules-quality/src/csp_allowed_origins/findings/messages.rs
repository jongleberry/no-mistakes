use super::super::load::Unread;
use super::{CspDirective, ParsedOrigin, UnanalyzableReason, UnanalyzableRef, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(in crate::csp_allowed_origins) fn origin_finding(
    file: &str,
    line: usize,
    directive: CspDirective,
    origin: &ParsedOrigin,
    csp_label: &str,
    custom_message: Option<&str>,
) -> RuleFinding {
    let origin_str = origin.display();
    let directive = directive.as_str();
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.to_owned(),
        line,
        message: custom_message.map(str::to_owned).unwrap_or_else(|| {
            format!(
                "Origin '{origin_str}' used for {directive} is not allowed by CSP in {csp_label}. Add '{origin_str}' to {directive} in {csp_label} or remove the third-party origin."
            )
        }),
        import: None,
        target: None,
    }
}

pub(in crate::csp_allowed_origins) fn unanalyzable_finding(
    file: &str,
    item: &UnanalyzableRef,
    csp_label: &str,
    custom_message: Option<&str>,
) -> RuleFinding {
    let message = custom_message.map(str::to_owned).unwrap_or_else(|| match item.reason {
        UnanalyzableReason::DynamicUrl(directive) => {
            let dir = directive.as_str();
            format!(
                "Dynamic URL used for {dir} cannot be statically verified against CSP in {csp_label}. Use a static origin literal (or a static origin prefix such as 'https://host/...') or set options.unanalyzable to 'advise' or 'ignore'."
            )
        }
        UnanalyzableReason::UnparsedUrl(directive) => {
            let dir = directive.as_str();
            format!(
                "Malformed network URL used for {dir} cannot be statically verified against CSP in {csp_label}. Use a valid origin URL (for example 'https://example.com/path') or set options.unanalyzable to 'advise' or 'ignore'."
            )
        }
        UnanalyzableReason::DynamicLinkRel => format!(
            "Dynamic <link> rel/as attribute cannot be mapped to a CSP directive for {csp_label}. Use static rel/as literals or set options.unanalyzable to 'advise' or 'ignore'."
        ),
    });
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.to_owned(),
        line: item.line,
        message,
        import: None,
        target: Some("unanalyzable".into()),
    }
}

pub(in crate::csp_allowed_origins) fn csp_unanalyzable_finding(
    file: &str,
    unread: Unread,
    custom_message: Option<&str>,
) -> RuleFinding {
    let (line, message) = match unread {
        Unread::Value(line) => (line, format!(
            "Dynamic CSP policy expression in {file} cannot be statically resolved. Use static string literals (or a static array join with literal or nonce/hash template elements) or set options.unanalyzable to 'advise' or 'ignore'."
        )),
        Unread::Header(line) => (line, format!(
            "The header that sends this CSP policy in {file} cannot be statically resolved, so the policy may be report-only. Name the header with a string literal or a const of the same file, and read the policy only where that header is set, or set options.unanalyzable to 'advise' or 'ignore'."
        )),
    };
    let message = custom_message.map_or(message, str::to_owned);
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.to_owned(),
        line,
        message,
        import: None,
        target: Some("unanalyzable".into()),
    }
}

pub(in crate::csp_allowed_origins) fn parse_error_finding(
    file: &str,
    csp_label: &str,
    custom_message: Option<&str>,
) -> RuleFinding {
    let message = custom_message.map(str::to_owned).unwrap_or_else(|| {
        format!(
            "Target file {file} failed to parse and cannot be statically verified against CSP in {csp_label}. Fix the syntax error or set options.unanalyzable to 'advise' or 'ignore'."
        )
    });
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.to_owned(),
        line: 1,
        message,
        import: None,
        target: Some("unanalyzable".into()),
    }
}
