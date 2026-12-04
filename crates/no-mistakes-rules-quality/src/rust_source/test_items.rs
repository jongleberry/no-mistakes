use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

mod ast;

pub const RULE_ID: &str = "rust-no-inline-tests";

pub(super) fn findings_from_parsed(
    path: &Path,
    root: &Path,
    parsed: &syn::File,
) -> Vec<RuleFinding> {
    let file = relative_slash_path(root, path);
    ast::cfg_test_lines(parsed)
        .into_iter()
        .map(|line| RuleFinding { causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line,
            message: "inline #[cfg(test)] item - move test-only code to a sibling test module and keep only #[cfg(test)] mod tests; in source".to_string(),
            import: None,
            target: None, uncovered_lines: Vec::new()
        })
        .collect()
}
