use no_mistakes_rule_kernel::{
    disable_comments::has_disable_file_comment, finding::RuleFinding, paths::relative_slash_path,
};
use std::path::Path;

pub const RULE_ID: &str = "agents-md-max-size";

pub fn check_content_with_deferred_suppression(
    path: &Path,
    root: &Path,
    max_lines: usize,
    max_chars: usize,
    content: &str,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    if !defer_suppression && has_disable_file_comment(content, RULE_ID) {
        return Vec::new();
    }
    let file = relative_slash_path(root, path);
    let mut findings = Vec::new();
    let line_count = count_lines(content);
    if line_count > max_lines {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line: 1,
            message: format!(
                "{line_count} lines (max {max_lines}) - trim to keep agent context lean"
            ),
            import: None,
            target: Some("max-lines".to_string()),
        });
    }
    let char_count = content.chars().count();
    if char_count > max_chars {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file,
            line: 1,
            message: format!(
                "{} - trim to keep agent context lean",
                format_char_budget(content, char_count, max_chars)
            ),
            import: None,
            target: Some("max-chars".to_string()),
        });
    }
    findings
}

pub fn check_advisory_content(
    path: &Path,
    root: &Path,
    max_chars: usize,
    threshold: usize,
    content: &str,
    defer_suppression: bool,
) -> Option<RuleFinding> {
    if !defer_suppression && has_disable_file_comment(content, RULE_ID) {
        return None;
    }
    let char_count = content.chars().count();
    if char_count > max_chars {
        return None;
    }
    let remaining = max_chars - char_count;
    if remaining > threshold {
        return None;
    }
    Some(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, path),
        line: 1,
        message: format!(
            "{} - consider moving detail into linked docs before editing",
            format_char_budget(content, char_count, max_chars)
        ),
        import: None,
        target: Some("near-max-chars".to_string()),
    })
}

fn format_char_budget(content: &str, char_count: usize, max_chars: usize) -> String {
    let byte_count = content.len();
    if char_count > max_chars {
        let over = char_count - max_chars;
        format!("{char_count} characters / {byte_count} bytes (max {max_chars}, {over} over)")
    } else {
        let remaining = max_chars - char_count;
        format!(
            "{char_count} characters / {byte_count} bytes (max {max_chars}, {remaining} remaining)"
        )
    }
}

fn count_lines(content: &str) -> usize {
    if content.is_empty() {
        return 0;
    }
    let newlines = content.bytes().filter(|&b| b == b'\n').count();
    if content.ends_with('\n') {
        newlines
    } else {
        newlines + 1
    }
}

#[cfg(test)]
mod tests;
