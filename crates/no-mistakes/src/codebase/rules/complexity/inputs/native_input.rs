use super::{unanalyzable_source, CollectedFileComplexity, Path, RULE_ID};
use no_mistakes_metrics::FunctionComplexity;

/// The input for one C# or Swift file.
pub(super) fn native_input(
    root: &Path,
    path: &Path,
    file: String,
    result: Result<Vec<FunctionComplexity>, String>,
) -> CollectedFileComplexity {
    let (functions, unanalyzable) = match result {
        Ok(functions) => (functions, Vec::new()),
        Err(error) => {
            let finding = unanalyzable_source(root, path, RULE_ID, error);
            (Vec::new(), vec![finding])
        }
    };
    CollectedFileComplexity {
        skipped_generated: false,
        file,
        functions,
        unanalyzable,
    }
}
