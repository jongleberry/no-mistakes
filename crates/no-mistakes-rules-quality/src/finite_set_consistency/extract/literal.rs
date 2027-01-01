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
    let label = match &key {
        Target::NestedArray { property, .. } | Target::TypeProperty { property, .. } => {
            format!("{target}.{property}")
        }
        _ => target.to_owned(),
    };
    let mut report = |line, reason: &str| {
        issues.push(ExtractionIssue {
            file: relative_slash_path(root, path),
            line,
            message: format!("`{label}` is unanalyzable: {reason}. Provide a {expected}."),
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
                    "`{label}` is unanalyzable: only TypeScript and JavaScript files are read. Move the declaration to such a file and point `file` at it."
                ),
                target: Some(target.to_string()),
            });
        }
        return 1;
    };
    if let Some((line, error)) = file.error {
        report(line, error);
        return line;
    }
    let Some(set) = file.set else {
        // For the other kinds this is an empty set, which `minSize` can reject.
        if key.module_level_only() {
            report(1, "declaration not found");
        }
        return 1;
    };
    for line in &set.unsupported {
        let reason = match key {
            Target::NestedArray { .. } => set.property_error.unwrap_or("unsupported array element"),
            Target::TypeProperty { .. } => set
                .property_error
                .unwrap_or("missing or unsupported property"),
            _ => "unsupported computed or non-literal member",
        };
        report(*line, reason);
    }
    values.extend(set.values.iter().cloned());
    set.line
}
