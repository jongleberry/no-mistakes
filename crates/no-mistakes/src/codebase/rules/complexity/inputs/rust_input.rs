use super::{unanalyzable_source, CollectedFileComplexity, Path, RULE_ID};
use no_mistakes_metrics::RustComplexityReport;
use no_mistakes_rule_kernel::source_access::input_failure;

pub(super) fn rust_input(
    root: &Path,
    path: &Path,
    file: String,
    result: Result<RustComplexityReport, String>,
) -> CollectedFileComplexity {
    match result {
        Ok(report) => {
            let unanalyzable = report
                .opaque_macro_locations
                .into_iter()
                .map(|(line, column)| {
                    let mut finding = input_failure(
                        root,
                        path,
                        RULE_ID,
                        format!("could not analyze Rust macro arguments on line {line}, column {column}"),
                        "the file is valid Rust, so move the branches out of the macro, or add a suppression with a reason,",
                    );
                    finding.line = line;
                    finding
                })
                .collect();
            CollectedFileComplexity {
                skipped_generated: false,
                file,
                functions: report.functions,
                unanalyzable,
            }
        }
        Err(error) => CollectedFileComplexity {
            skipped_generated: false,
            file,
            functions: Vec::new(),
            unanalyzable: vec![unanalyzable_source(
                root,
                path,
                RULE_ID,
                format!("failed to parse Rust source: {error}"),
            )],
        },
    }
}
