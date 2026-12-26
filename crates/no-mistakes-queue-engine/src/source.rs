use std::path::Path;

pub fn relative_string(root: &Path, path: &Path) -> String {
    no_mistakes_rule_kernel::paths::relative_slash_path(root, path)
}

pub fn line_number(source: &str, start: u32) -> usize {
    no_mistakes_ts_analysis::text::line_number(source, start)
}
