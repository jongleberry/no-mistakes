use super::options::Target;
use super::RULE_ID;
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::path::Path;
pub(super) fn missing_finding(
    root: &Path,
    prefix: Option<&str>,
    file: &Path,
    site: &super::evaluate::Call<'_>,
    target: &Target,
    detail: &str,
) -> RuleFinding {
    let body = format!(
        "`{}` ({}) {detail}; throwing a rate-limit error with no delay drops the provider's Retry-After — pass the positive delay duration",
        site.source_callee,
        target.label()
    );
    let message = match prefix {
        Some(prefix) => format!("{prefix}: {body}"),
        None => body,
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, file),
        line: site.line.max(1) as usize,
        message,
        import: Some(site.source_callee.to_owned()),
        target: Some(target.label()),
    }
}

pub fn unanalyzable_finding(
    root: &Path,
    prefix: Option<&str>,
    file: &Path,
    line: u32,
    callee: Option<&str>,
    detail: &str,
) -> RuleFinding {
    let body = format!(
        "{RULE_ID} could not verify delay ({detail}); pass a statically visible positive delay or suppress with a reason"
    );
    let message = match prefix {
        Some(prefix) => format!("{prefix}: {body}"),
        None => body,
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, file),
        line: line.max(1) as usize,
        message,
        import: callee.map(str::to_owned),
        target: Some("unanalyzable".to_string()),
    }
}

#[cfg(test)]
#[path = "format_tests.rs"]
mod tests;
