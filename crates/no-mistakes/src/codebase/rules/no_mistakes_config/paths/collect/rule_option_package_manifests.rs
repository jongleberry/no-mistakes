use super::{Field, Kind, Ref};
use crate::config::v2::schema::RuleOptions as Value;
use no_mistakes_invocation::RepoPath;

pub(super) fn allowed_package_manifests_at(value: &Value, field: &Field, refs: &mut Vec<Ref>) {
    let Some(values) = value.get("allowedPackages").and_then(Value::as_sequence) else {
        return;
    };
    for (index, item) in values.enumerate() {
        let Some(path) = item.get("manifest").and_then(Value::as_str) else {
            continue;
        };
        let normalized = RepoPath::parse(path).ok().map(RepoPath::into_string);
        let path = normalized.as_deref().unwrap_or_else(|| path.trim());
        if path.is_empty() {
            continue;
        }
        let field = field.key("allowedPackages").index(index).key("manifest");
        refs.push(Ref {
            field: field.label,
            origin: field.origin,
            rule_index: field.rule_index,
            kind: Kind::File,
            value: path.to_string(),
            glob: None,
        });
    }
}
