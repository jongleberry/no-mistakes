//! The names that give an `include` or `exclude` list its patterns. The value of a name
//! can be out of date, and only the reader of the whole module knows which names change.
use super::super::super::config_module::changed_names;
use super::super::super::ImportBinding;
use super::super::static_members::member_chain;
use super::super::Ctx;
use super::{resolve_element_string, resolve_pattern_expr, static_local_member};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::{ListSource, Options};
use anyhow::Result;
use oxc_ast::ast::{ArrayExpressionElement, Expression, Program};
use std::collections::BTreeSet;

mod holders;

/// Adds the objects that gave these fields: a statement such as
/// `groups.unit.include.push('...')` changes the list behind `...groups.unit`.
pub(in super::super) fn add_holders(
    options: &mut Options,
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) {
    let names = holders::of_value(value, ctx);
    if names.is_empty() {
        return;
    }
    let source = |patterns| ListSource {
        module: ctx.path.to_path_buf(),
        names: names.clone(),
        patterns,
    };
    if options.include.is_some() {
        options.include_sources.push(source(Vec::new()));
    }
    if let Some(exclude) = options.exclude.clone() {
        options.exclude_sources.push(source(exclude));
    }
}

pub(in super::super) fn of_include(list: &Expression<'_>, ctx: &Ctx<'_, '_>) -> ListSource {
    let mut names = Names::default();
    collect(list, ctx, &mut names);
    ListSource {
        module: ctx.path.to_path_buf(),
        names: names.roots,
        patterns: Vec::new(),
    }
}

/// One source per spread of an `exclude` list, so a list that changes takes only its own
/// patterns away.
pub(in super::super) fn of_list(
    list: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
) -> Result<Vec<ListSource>> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(list) else {
        return Ok(of_named(list, &[], ctx)?.into_iter().collect());
    };
    let entries = array
        .elements
        .iter()
        .filter_map(|item| item.as_expression());
    let written = entries
        .filter_map(|entry| resolve_element_string(entry, ctx))
        .collect::<Vec<_>>();
    let mut sources = Vec::new();
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            sources.extend(of_named(&spread.argument, &written, ctx)?);
        }
    }
    Ok(sources)
}

fn of_named(
    value: &Expression<'_>,
    written: &[String],
    ctx: &mut Ctx<'_, '_>,
) -> Result<Option<ListSource>> {
    let mut names = Names::default();
    collect(value, ctx, &mut names);
    if names.roots.is_empty() {
        return Ok(None);
    }
    let read = resolve_pattern_expr(value, ctx, "exclude", true)?;
    let mut patterns = read.unwrap_or_default().values;
    patterns.retain(|pattern| !written.contains(pattern));
    Ok(Some(ListSource {
        module: ctx.path.to_path_buf(),
        names: names.roots,
        patterns,
    }))
}

/// Whether the list takes a name that a statement changes or assigns again, so that its
/// value is unknown. A name that is declared nowhere stays an error.
pub(in super::super) fn takes_changed_name(list: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut names = Names::default();
    collect(list, ctx, &mut names);
    !names.roots.is_disjoint(&ctx.reassigned)
}

/// Whether the module changes a list that it takes from another one and exports again.
pub(super) fn changed_import<'a>(
    program: &Program<'a>,
    list: &ImportBinding,
    ctx: &Ctx<'a, '_>,
) -> bool {
    let changed = changed_names(program, ctx);
    ctx.imports.iter().any(|(name, import)| {
        import.source == list.source
            && (import.imported == list.imported || import.imported == "*")
            && changed.contains(name)
    })
}

/// Whether the module changes the list that it exports, through any name that holds it.
pub(super) fn changed_in_module<'a>(
    program: &Program<'a>,
    exported: &Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> bool {
    let mut names = Names::default();
    collect(exported, ctx, &mut names);
    let holders = ctx.bindings.iter();
    let holders = holders.filter(|(_, value)| std::ptr::eq(**value, exported));
    names.roots.extend(holders.map(|(name, _)| name.clone()));
    !names.roots.is_disjoint(&changed_names(program, ctx))
}

#[derive(Default)]
struct Names {
    roots: BTreeSet<String>,
    followed: BTreeSet<String>,
}

fn collect(value: &Expression<'_>, ctx: &Ctx<'_, '_>, names: &mut Names) {
    let (root, path, bound) = match unwrap_ts_wrappers(value) {
        Expression::ArrayExpression(array) => {
            for element in &array.elements {
                if let ArrayExpressionElement::SpreadElement(spread) = element {
                    collect(&spread.argument, ctx, names);
                }
            }
            return;
        }
        Expression::Identifier(identifier) => {
            let name = identifier.name.to_string();
            let bound = ctx.bindings.get(&name).copied();
            (name.clone(), name, bound)
        }
        Expression::StaticMemberExpression(member) => {
            let Some((root, chain)) = member_chain(member) else {
                return;
            };
            let bound = static_local_member(&root, &chain, &ctx.bindings, &ctx.reassigned);
            let path = format!("{root}.{}", chain.join("."));
            (root, path, bound)
        }
        _ => return,
    };
    names.roots.insert(root);
    if let Some(bound) = bound.filter(|_| names.followed.insert(path)) {
        collect(bound, ctx, names);
    }
}
