use super::super::Target;
use super::{relative_slash_path, BTreeSet, ExtractionIssue, FiniteSetInputs, Path};
use no_mistakes_ts_facts::extract::is_indexable;

pub(super) fn extract(
    root: &Path,
    path: &Path,
    key: Target,
    inputs: &dyn FiniteSetInputs,
    values: &mut BTreeSet<String>,
    issues: &mut Vec<ExtractionIssue>,
) -> usize {
    let (target, expected) = (key.name(), key.expected());
    let mut report = |line, reason: &str| {
        issues.push(ExtractionIssue {
            file: relative_slash_path(root, path),
            line,
            message: format!("`{target}` is unanalyzable: {reason}. Provide a {expected}."),
            target: Some(target.to_string()),
        });
    };
    let Some(file) = inputs.literal_set(path, &key) else {
        if is_indexable(path) {
            report(1, "missing prepared TypeScript facts");
        } else {
            issues.push(ExtractionIssue {
                file: relative_slash_path(root, path),
                line: 1,
                message: format!(
                    "`{target}` is unanalyzable: only TypeScript and JavaScript files are read. Move the declaration to such a file and point `file` at it."
                ),
                target: Some(target.to_string()),
            });
        }
        return 1;
    };
    if let Some(error) = file.error {
        report(1, error);
        return 1;
    }
    let Some(set) = file.set else {
        // For the other kinds this is an empty set, which `minSize` can reject.
        if key.module_level_only() {
            report(1, "declaration not found");
        }
        return 1;
    };
    for line in &set.unsupported {
        report(*line, "unsupported computed or non-literal member");
    }
    values.extend(set.values.iter().cloned());
    set.line
}
