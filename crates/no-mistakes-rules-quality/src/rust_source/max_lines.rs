use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub const RULE_ID: &str = "rust-max-lines-per-file";

pub(super) fn check_limit(
    path: &Path,
    root: &Path,
    code_lines: usize,
    limit: usize,
) -> Option<RuleFinding> {
    if code_lines <= limit {
        return None;
    }
    Some(RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, path),
        line: 1,
        message: format!("{code_lines} code lines (max {limit}) - split into smaller modules"),
        import: None,
        target: None,
        uncovered_lines: Vec::new(),
    })
}
