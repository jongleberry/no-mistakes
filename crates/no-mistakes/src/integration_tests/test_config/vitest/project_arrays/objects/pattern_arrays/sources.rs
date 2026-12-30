//! The names that give an `include` or `exclude` list its patterns. The value of a name
//! can be out of date, and only the reader of the whole module knows which names change.
use super::super::super::config_module::changed_names;
use super::super::super::{root_spreads, ImportBinding};
use super::super::setup_imports::exported_setup_expression;
use super::super::static_members::member_chain;
use super::super::{expression_object, shared, Ctx};
use super::{resolve_element_string, resolve_pattern_expr, static_local_member};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::ListSource;
use anyhow::Result;
use oxc_ast::ast::{ArrayExpressionElement, Expression, Program};
use std::collections::{BTreeMap, BTreeSet};

mod holders;
mod record;
pub(in super::super) use record::{add_export_holders, add_holders, add_reexport_holders};

pub(in super::super) fn of_include(list: &Expression<'_>, ctx: &Ctx<'_, '_>) -> ListSource {
    let mut names = Names::default();
    collect(list, ctx, &mut names);
    ListSource {
        module: ctx.path.to_path_buf(),
        names: names.roots,
        patterns: Vec::new(),
        bare: false,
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
        bare: false,
    }))
}

/// Whether the list takes a name that a statement changes or assigns again, so that its
/// value is unknown. A name that is declared nowhere stays an error.
pub(in super::super) fn takes_changed_name(list: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut names = Names::default();
    collect(list, ctx, &mut names);
    !names.roots.is_disjoint(&ctx.reassigned)
}

/// The names by which a module can change what it takes from another one and passes on.
pub(in super::super) fn import_names(
    imports: &BTreeMap<String, ImportBinding>,
    passed: &ImportBinding,
) -> BTreeSet<String> {
    let same = imports.iter().filter(|(_, import)| {
        import.source == passed.source
            && (import.imported == passed.imported || import.imported == "*")
    });
    same.map(|(name, _)| name.clone()).collect()
}

/// Whether the module changes a list that it takes from another one and exports again.
pub(in super::super) fn changed_import<'a>(
    program: &Program<'a>,
    list: &ImportBinding,
    ctx: &Ctx<'a, '_>,
) -> bool {
    !import_names(&ctx.imports, list).is_disjoint(&changed_names(program, ctx))
}

/// Whether the module changes a list that it exports, through any name that holds it.
/// `list` is the member of the exported object, or the exported value itself.
pub(in super::super) fn changed_in_module<'a>(
    program: &Program<'a>,
    exported: &'a Expression<'a>,
    member: Option<&str>,
    list: &'a Expression<'a>,
    ctx: &Ctx<'a, '_>,
) -> bool {
    !list_names(exported, member, list, ctx).is_disjoint(&changed_names(program, ctx))
}

pub(in super::super) fn list_names(
    exported: &Expression<'_>,
    member: Option<&str>,
    list: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> BTreeSet<String> {
    let mut names = Names::default();
    collect(list, ctx, &mut names);
    let same = ctx
        .bindings
        .iter()
        .filter(|(_, value)| std::ptr::eq(**value, exported));
    names.roots.extend(same.map(|(name, _)| name.clone()));
    if let Some(object) = expression_object(exported, &ctx.bindings).filter(|_| member.is_some()) {
        names.roots.extend(holders::of_object(object, member, ctx));
    }
    names.roots
}

/// The same for an export, or one of its members, that is looked up by name.
pub(in super::super::super) fn changes_export<'a>(
    program: &'a Program<'a>,
    exported: &str,
    member: Option<&str>,
    ctx: &Ctx<'a, '_>,
) -> bool {
    let Some(value) = exported_setup_expression(program, &ctx.bindings, exported) else {
        let import = root_spreads::sourced_reexport(program, exported)
            .or_else(|| root_spreads::imported_reexport(program, exported));
        return import.is_some_and(|import| changed_import(program, &import, ctx));
    };
    let selected = member.and_then(|member| {
        let object = expression_object(value, &ctx.bindings)?;
        shared::property_expression_deep(object, member, &ctx.bindings)
    });
    changed_in_module(program, value, member, selected.unwrap_or(value), ctx)
}

#[derive(Default)]
struct Names {
    roots: BTreeSet<String>,
    followed: BTreeSet<String>,
}

fn collect(value: &Expression<'_>, ctx: &Ctx<'_, '_>, names: &mut Names) {
    let (path, bound) = match unwrap_ts_wrappers(value) {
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
            names.roots.insert(name.clone());
            (name, bound)
        }
        Expression::StaticMemberExpression(member) => {
            let Some((root, chain)) = member_chain(member) else {
                return;
            };
            names.roots.extend(holders::of_value(value, ctx));
            let bound = static_local_member(&root, &chain, &ctx.bindings, &ctx.reassigned);
            (format!("{root}.{}", chain.join(".")), bound)
        }
        _ => return,
    };
    if let Some(bound) = bound.filter(|_| names.followed.insert(path)) {
        collect(bound, ctx, names);
    }
}
