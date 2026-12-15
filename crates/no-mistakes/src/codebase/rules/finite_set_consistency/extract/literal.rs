use super::{Path, TsFactLookup, BTreeSet, ExtractionIssue, relative_slash_path};
use crate::codebase::ts_source::facts::literal_sets::Target;

pub(super) fn extract(
    root: &Path,
    path: &Path,
    key: Target,
    facts: Option<&dyn TsFactLookup>,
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
        })
    };
    let Some(file) = facts.and_then(|map| map.get_ts_facts(path)) else {
        report(1, "missing prepared TypeScript facts");
        return 1;
    };
    if let Some(error) = file
        .operational_error
        .as_ref()
        .or(file.parse_error.as_ref())
    {
        report(1, error);
        return 1;
    }
    let Some(set) = file.literal_sets.as_ref().and_then(|sets| sets.get(&key)) else {
        report(1, "declaration not found");
        return 1;
    };
    for line in &set.unsupported {
        report(*line, "unsupported computed or non-literal member");
    }
    values.extend(set.values.iter().cloned());
    set.line
}
