use no_mistakes_postgres_engine::TrustedSqlTag;
use no_mistakes_ts_facts::extract::ValueFlowFacts;
use no_mistakes_ts_facts::extract::{
    ImportKind, ImportedBinding, ImportedBindingKind, ValueBinding, ValueCall, ValueExpression,
};

#[derive(Clone, Copy)]
pub struct TagFacts<'a> {
    pub imported_bindings: &'a [ImportedBinding],
    pub value_flow: &'a ValueFlowFacts,
}

pub fn is_fragment_binding(
    ts: TagFacts<'_>,
    tags: &[TrustedSqlTag],
    binding: &ValueBinding,
) -> bool {
    if binding.owner.is_some() || !binding.immutable {
        return false;
    }
    let ValueExpression::Call(start, end) = binding.value else {
        return false;
    };
    ts.value_flow.tagged_templates.contains_key(&(start, end))
        && ts
            .value_flow
            .calls
            .iter()
            .find(|call| call.offset == start && call.end == end)
            .is_some_and(|call| call.arguments.len() == 1 && trusted_tag_call(ts, tags, call))
}

pub fn has_tagged_query(ts: TagFacts<'_>, tags: &[TrustedSqlTag]) -> bool {
    !ts.value_flow.tagged_templates.is_empty()
        && ts
            .value_flow
            .calls
            .iter()
            .any(|call| trusted_tag_call(ts, tags, call))
}

fn trusted_tag_call(ts: TagFacts<'_>, tags: &[TrustedSqlTag], call: &ValueCall) -> bool {
    let path = match &call.callee {
        ValueExpression::Named { name, .. } => name,
        _ => &call.source_callee,
    };
    let Some(ValueExpression::Named { scope, .. }) = tag_root(&call.callee, path) else {
        return false;
    };
    scope.is_none_or(|scope| scope == 0)
        && ts
            .value_flow
            .tagged_templates
            .get(&(call.offset, call.end))
            .is_some_and(|info| !path.contains('.') || info.member_unchanged)
        && binding_is_tag(ts, tags, path)
}

fn tag_matches(ts: TagFacts<'_>, local: &str, tag: &TrustedSqlTag) -> bool {
    if tag.module.is_empty() || tag.name.is_empty() {
        return false;
    }
    let (local, suffix) = local.split_at(local.find('.').unwrap_or(local.len()));
    bindings(ts).any(|binding| {
        binding.local == local && !binding.is_type_only && import_is_tag(binding, tag, suffix)
    })
}

pub fn imported_with_kind<'a>(
    ts: TagFacts<'a>,
    local: &str,
) -> Option<(&'a ImportedBinding, ImportKind)> {
    imported_bindings_with_kind(ts)
        .find(|(binding, _)| !binding.is_type_only && binding.local == local)
}

pub fn imported_bindings_with_kind(
    ts: TagFacts<'_>,
) -> impl Iterator<Item = (&ImportedBinding, ImportKind)> {
    ts.imported_bindings
        .iter()
        .map(|binding| {
            let kind = if binding.is_type_only {
                ImportKind::Type
            } else {
                ImportKind::Static
            };
            (binding, kind)
        })
        .chain(
            ts.value_flow
                .commonjs_imported_bindings
                .iter()
                .map(|binding| (binding, ImportKind::Require)),
        )
}

pub fn binding_is_tag(ts: TagFacts<'_>, tags: &[TrustedSqlTag], local: &str) -> bool {
    tags.iter().any(|tag| tag_matches(ts, local, tag))
}

pub fn exported_name(binding: &ImportedBinding) -> String {
    if binding.kind == ImportedBindingKind::Default {
        "default".to_string()
    } else {
        binding.imported.clone()
    }
}

fn bindings(ts: TagFacts<'_>) -> impl Iterator<Item = &ImportedBinding> {
    ts.imported_bindings
        .iter()
        .chain(ts.value_flow.commonjs_imported_bindings.iter())
}

fn import_is_tag(binding: &ImportedBinding, tag: &TrustedSqlTag, suffix: &str) -> bool {
    if !module_matches(&binding.specifier, &tag.module) {
        return false;
    }
    if tag.name == "default" && suffix.is_empty() {
        binding.kind == ImportedBindingKind::Default || binding.imported == "default"
    } else {
        binding.kind == ImportedBindingKind::Named
            && tag.name.strip_suffix(suffix) == Some(binding.imported.as_str())
    }
}

pub fn module_matches(specifier: &str, module: &str) -> bool {
    specifier == module
        || specifier
            .strip_prefix(module)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Compare each member separately so a computed key containing a dot cannot
/// stand in for two successive property reads.
pub(crate) fn tag_root<'a>(
    mut value: &'a ValueExpression,
    mut path: &str,
) -> Option<&'a ValueExpression> {
    while let ValueExpression::Member(object, key) = value {
        let (rest, last) = path.rsplit_once('.')?;
        if last != key || last.is_empty() {
            return None;
        }
        path = rest;
        value = object;
    }
    matches!(value, ValueExpression::Named { name, .. } if name == path).then_some(value)
}
