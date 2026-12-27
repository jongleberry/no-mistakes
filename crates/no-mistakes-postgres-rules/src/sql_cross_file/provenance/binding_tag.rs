//! Import identity for SQL tags and default-library binds.
use super::bindings::Bindings;
use no_mistakes_ts_facts::extract::{ImportedBindingKind, ValueCall, ValueExpression};

use std::path::Path;

const MODULE: &str = "sql-template-strings";

/// True when `value_call` is a template tagged with the `sql-template-strings`
/// default or `SQL` import. Every hole is a bind, including those of a chain
/// head or `.append(sql\`..\`)` part; raw `.append(expr)` arguments are not
/// tagged calls and stay candidates. A parameter or local with the tag's name
/// shadows the import, so it is not the library tag.
pub(super) fn is_bind_tag(bindings: &Bindings<'_>, file: &Path, value_call: &ValueCall) -> bool {
    is_parameterized_tag(bindings, file, value_call, &[])
}

pub fn is_parameterized_tag(
    bindings: &Bindings<'_>,
    file: &Path,
    value_call: &ValueCall,
    tags: &[no_mistakes_postgres_engine::TrustedSqlTag],
) -> bool {
    if !matches!(value_call.arguments.first(), Some(ValueExpression::Unknown)) {
        return false;
    }
    let path = value_call.source_callee.as_str();
    let Some(root) = crate::sql_fragment_escape::tags::tag_root(&value_call.callee, path) else {
        return false;
    };
    let (name, suffix) = path.split_at(path.find('.').unwrap_or(path.len()));
    if shadowed(bindings, file, name, root) {
        return false;
    }
    bindings.facts.get_ts_facts(file).is_some_and(|ts| {
        ts.imported_bindings.iter().any(|import| {
            !import.is_type_only
                && import.local == name
                && ((suffix.is_empty()
                    && import.specifier == MODULE
                    && match import.kind {
                        ImportedBindingKind::Default => true,
                        ImportedBindingKind::Named => {
                            matches!(import.imported.as_str(), "default" | "SQL")
                        }
                        ImportedBindingKind::Namespace => false,
                    })
                    || ts
                        .value_flow
                        .tagged_templates
                        .get(&(value_call.offset, value_call.end))
                        .is_some_and(|info| suffix.is_empty() || info.member_unchanged)
                        && import.kind == ImportedBindingKind::Named
                        && tags.iter().any(|tag| {
                            !tag.module.is_empty()
                                && !tag.name.is_empty()
                                && tag.name.strip_suffix(suffix) == Some(import.imported.as_str())
                                && (import.specifier == tag.module
                                    || import.specifier.starts_with(&format!("{}/", tag.module)))
                        }))
        })
    })
}

/// Spans of the bind-tag calls; every call nested in one is a bind expression.
pub(super) fn bind_spans(
    bindings: &Bindings<'_>,
    file: &Path,
    calls: &[std::sync::Arc<ValueCall>],
) -> Vec<(u32, u32)> {
    let tags = calls
        .iter()
        .filter(|call| is_bind_tag(bindings, file, call));
    tags.map(|call| (call.offset, call.end)).collect()
}

/// An executor call whose first argument is a tagged template (or a chain
/// headed by one) carries only options after it, never SQL text.
pub(super) fn leads_with_bind_tag(
    bindings: &Bindings<'_>,
    file: &Path,
    calls: &[std::sync::Arc<ValueCall>],
    expr: &ValueExpression,
) -> bool {
    let ValueExpression::Call(start, end) = expr else {
        return false;
    };
    calls
        .iter()
        .find(|call| call.offset == *start && call.end == *end)
        .is_some_and(|call| {
            is_bind_tag(bindings, file, call)
                || matches!(&call.callee, ValueExpression::Member(inner, _)
                    if leads_with_bind_tag(bindings, file, calls, inner))
        })
}

/// A parameter, function declaration, loop or catch binding, or local in scope
/// of the call. The callee's resolved scope is the nearest local that declares
/// the name; scope 0 and an unresolved scope are the module, whose import the
/// tag refers to.
fn shadowed(bindings: &Bindings<'_>, file: &Path, name: &str, callee: &ValueExpression) -> bool {
    let ValueExpression::Named { scope, offset, .. } = callee else {
        return false;
    };
    scope.is_some_and(|scope| scope != 0)
        || bindings
            .value(file, scope.unwrap_or(0), name, *offset)
            .is_some()
}

#[cfg(test)]
mod tests;
