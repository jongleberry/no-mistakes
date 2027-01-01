use super::{string_values, Field, Kind, Ref};
use crate::config::v2::schema::RuleOptions as Value;

pub(super) fn dockerfile_globs_at(value: &Value, field: &Field, refs: &mut Vec<Ref>) {
    let Some(globs) = value.get("dockerfileGlobs") else {
        return;
    };
    for (index, (authored, pattern)) in string_values(globs).into_iter().enumerate() {
        if pattern.is_empty() {
            continue;
        }
        let field = field.key("dockerfileGlobs").index_at(index, authored);
        refs.push(Ref {
            field: field.label,
            origin: field.origin,
            rule_index: field.rule_index,
            kind: Kind::RepositoryFileGlob,
            value: pattern.to_owned(),
            glob: None,
        });
    }
}
