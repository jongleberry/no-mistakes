use super::{unanalyzable_source, FileComplexityInput, Path, RULE_ID};
use no_mistakes_metrics::FunctionComplexity;

/// The input for one C# or Swift file.
pub(super) fn native_input(
    root: &Path,
    path: &Path,
    file: String,
    result: Result<Vec<FunctionComplexity>, String>,
) -> FileComplexityInput {
    let (functions, unanalyzable) = match result {
        Ok(functions) => (functions, Vec::new()),
        Err(error) => {
            let reason = format!("failed to parse source: {error}");
            let finding = unanalyzable_source(root, path, RULE_ID, reason);
            (Vec::new(), vec![finding])
        }
    };
    FileComplexityInput {
        file,
        functions,
        unanalyzable,
    }
}
