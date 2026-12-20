use super::super::Target;
use super::{relative_slash_path, BTreeSet, ExtractionIssue, FiniteSetInputs, Path};

pub(super) fn extract(
    root: &Path,
    path: &Path,
    key: Target,
    inputs: &dyn FiniteSetInputs,
    values: &mut BTreeSet<String>,
    issues: &mut Vec<ExtractionIssue>,
) -> usize {
    let (target, expected) = match &key {
        Target::Alias(name) => (name, "string literal type alias"),
        Target::Object(name) => (
            name,
            "const object with static keys and string literal values",
        ),
    };
    let mut report = |line, reason: &str| {
        issues.push(ExtractionIssue {
            file: relative_slash_path(root, path),
            line,
            message: format!(
                "`{target}` is unanalyzable: {reason}. Provide a top-level {expected}."
            ),
            target: Some(target.clone()),
        });
    };
    let Some(file) = inputs.literal_set(path, &key) else {
        report(1, "missing prepared TypeScript facts");
        return 1;
    };
    if let Some(error) = file.error {
        report(1, error);
        return 1;
    }
    let Some(set) = file.set else {
        report(1, "declaration not found");
        return 1;
    };
    for line in &set.unsupported {
        report(*line, "unsupported computed or non-literal member");
    }
    values.extend(set.values.iter().cloned());
    set.line
}
