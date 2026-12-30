use super::{Field, Kind, Ref};
use crate::config::v2::schema::RuleOptions as Value;
use crate::config::v2::schema::StringOrList;
use crate::config::v2::NoMistakesConfig;
mod rule_option_package_manifests;
mod rule_option_repository_globs;
mod rule_options;
pub(super) mod test_paths;
mod test_plan_paths;

pub(super) fn collect(config: &NoMistakesConfig, refs: &mut Vec<Ref>, origins: bool) {
    push_opt(
        refs,
        Field::new("frontendRoot", origins),
        Kind::Directory,
        config.frontend_root.as_deref(),
    );
    for (name, project) in &config.projects {
        push_opt(
            refs,
            Field::new("projects", origins).key(name).key("root"),
            Kind::Directory,
            project.root.as_deref(),
        );
    }
    test_paths::collect(config, refs, origins);
    test_plan_paths::collect(config, refs, origins);
    rule_options::collect(config, refs, origins);
}

pub(super) fn path_kind(value: &str) -> Kind {
    if value.contains('*') || value.contains('?') || value.contains('{') {
        Kind::Glob
    } else {
        Kind::File
    }
}

pub(crate) use crate::config::v2::test_plan::framework_plans as frameworks;

fn push_list(refs: &mut Vec<Ref>, field: Field, kind: Kind, values: &Option<StringOrList>) {
    let Some(values) = values else {
        return;
    };
    for (index, value) in values.values().iter().enumerate() {
        push(refs, field.index(index), kind, value);
    }
}

fn push_opt(refs: &mut Vec<Ref>, field: Field, kind: Kind, value: Option<&str>) {
    if let Some(value) = value {
        push(refs, field, kind, value);
    }
}

pub(super) fn push(refs: &mut Vec<Ref>, field: Field, kind: Kind, value: &str) {
    push_matching(refs, field, kind, value, None);
}

fn push_matching(refs: &mut Vec<Ref>, field: Field, kind: Kind, value: &str, glob: Option<String>) {
    if kind == Kind::LiteralRoot || (!value.is_empty() && !value.starts_with('!')) {
        refs.push(Ref {
            field: field.label,
            origin: field.origin,
            rule_index: field.rule_index,
            kind,
            value: value.to_string(),
            glob,
        });
    }
}

fn string_values(value: &Value) -> Vec<(usize, &str)> {
    if let Some(text) = value.as_str() {
        return vec![(0, text)];
    }
    value
        .as_sequence()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(i, v)| Some((i, v.as_str()?)))
        .collect()
}
