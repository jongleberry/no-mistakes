//! The members a `const` `.filter` of a closed string list keeps.
//!
//! `(typeof KEPT)[number]` still names every member of the unfiltered list, so
//! an identifier typed with it expands from the values the filter computes.
use super::derived::{self, Ctx, Vals};
use super::{unwrap_ts_wrappers, BindingPattern, Expression, Program, Statement};
use crate::embedded::walk::closed_values::ClosedValues;
use no_mistakes_ts_facts::derived_arrays::{expression_values, Val};
use oxc_ast::ast::{CallExpression, VariableDeclarator};

/// Unexported, unannotated top-level consts, the only ones considered.
pub(super) fn consts<'p, 'a>(
    program: &'p Program<'a>,
) -> impl Iterator<Item = &'p VariableDeclarator<'a>> {
    program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::VariableDeclaration(declaration) if declaration.kind.is_const() => {
                Some(&declaration.declarations)
            }
            _ => None,
        })
        .flatten()
        .filter(|item| item.type_annotation.is_none())
}

/// A callback that takes more than the element can reach the list and write it.
fn sees_only_elements(call: &CallExpression<'_>) -> bool {
    let [argument] = call.arguments.as_slice() else {
        return false;
    };
    let Some(Expression::ArrowFunctionExpression(arrow)) = argument.as_expression() else {
        return false;
    };
    arrow.params.items.len() == 1 && arrow.params.rest.is_none()
}

/// The list a chain of only `.filter` calls starts from.
pub(super) fn root<'p>(mut expr: &'p Expression<'_>) -> Option<&'p str> {
    let mut filtered = false;
    while let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if member.property.name != "filter" || !sees_only_elements(call) {
            return None;
        }
        expr = &member.object;
        filtered = true;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) if filtered => Some(id.name.as_str()),
        _ => None,
    }
}

/// The list each filtered const starts from.
pub(super) fn roots<'p>(program: &'p Program<'_>) -> impl Iterator<Item = &'p str> {
    consts(program).filter_map(|item| root(item.init.as_ref()?))
}

/// Reading a list of strings to filter it cannot change it. A list of objects
/// shares them with the result, so it keeps the ordinary rule.
pub(super) fn note_reads(
    program: &Program<'_>,
    strings: &crate::fx::FxHashSet<String>,
    safe: &mut crate::fx::FxHashSet<u32>,
) {
    for init in consts(program).filter_map(|item| item.init.as_ref()) {
        if root(init).is_some_and(|name| strings.contains(name)) {
            derived::note_spread(init, 0, safe, &mut Default::default());
        }
    }
}

/// The members, when every one is a string.
pub(super) fn strings(values: &[Val]) -> Option<Vec<String>> {
    values
        .iter()
        .map(|value| match value {
            Val::Str(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Each filtered list whose members are all known, by name.
pub(super) fn values(
    program: &Program<'_>,
    closed: &Vals,
    unsafe_names: &crate::fx::FxHashSet<String>,
    source: &str,
) -> Vec<(String, Vec<String>)> {
    consts(program)
        .filter_map(|item| {
            let BindingPattern::BindingIdentifier(name) = &item.id else {
                return None;
            };
            let init = item.init.as_ref()?;
            let list = root(init)?;
            strings(closed.get(list)?)?;
            if unsafe_names.contains(name.name.as_str()) {
                return None;
            }
            let values = strings(&expression_values(init, &Ctx::new(closed, source)).ok()?)?;
            Some((name.name.to_string(), values))
        })
        .collect()
}

impl ClosedValues {
    /// The strings a type query on the array `name`, declared in `scope`, names.
    /// A filtered list is module-level only.
    pub(in crate::embedded::walk::closed_values) fn members(
        &self,
        scope: usize,
        name: &str,
    ) -> Option<Vec<String>> {
        let declared = self.const_literal_arrays.get(scope)?.get(name);
        declared
            .or_else(|| self.domains.filtered.get(name).filter(|_| scope == 0))
            .filter(|values| !values.is_empty())
            .cloned()
    }
}
