use super::{unanalyzable_source, FileComplexityInput, Path, RULE_ID};
use no_mistakes_metrics::RustComplexityReport;

pub(super) fn rust_input(
    root: &Path,
    path: &Path,
    file: String,
    result: Result<RustComplexityReport, String>,
) -> FileComplexityInput {
    match result {
        Ok(report) => {
            let unanalyzable = report.opaque_macro_lines.first().map(|&line| {
                let lines = report
                    .opaque_macro_lines
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut finding = unanalyzable_source(
                    root,
                    path,
                    RULE_ID,
                    format!("could not analyze Rust macro arguments on line(s) {lines}"),
                );
                finding.line = line;
                finding
            });
            FileComplexityInput {
                file,
                functions: report.functions,
                unanalyzable,
            }
        }
        Err(error) => FileComplexityInput {
            file,
            functions: Vec::new(),
            unanalyzable: Some(unanalyzable_source(
                root,
                path,
                RULE_ID,
                format!("failed to parse Rust source: {error}"),
            )),
        },
    }
}
