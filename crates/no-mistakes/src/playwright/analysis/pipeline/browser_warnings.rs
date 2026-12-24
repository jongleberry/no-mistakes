use std::path::Path;

pub(crate) fn test_analysis_browser_warnings(
    test_analysis: &crate::playwright::analysis::types::TestFileAnalysis,
    root: &Path,
) -> Vec<String> {
    test_analysis
        .browser_setting_warnings
        .iter()
        .map(|warning| {
            let file = warning
                .config_file
                .strip_prefix(root)
                .unwrap_or(&warning.config_file)
                .display();
            let evidence = match warning.key {
                "baseURL" => format!(
                    "spec `{}` opens the absolute URL `{}`, which matched nothing",
                    warning.test_file, warning.usage
                ),
                _ => format!(
                    "spec `{}` uses `{}` with no readable attribute",
                    warning.test_file, warning.usage
                ),
            };
            format!(
                "`{}` in `{file}` at line {} cannot be read statically, and {evidence}; coverage and test selection may miss affected tests. Use a literal value.",
                warning.key, warning.config_line
            )
        })
        .collect()
}
