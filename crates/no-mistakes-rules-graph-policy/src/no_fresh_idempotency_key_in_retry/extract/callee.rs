//! Binding-resolved callee and member-path extraction using OXC `Scoping`.

use super::super::facts::{FileFacts, SymId, Target};
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::{Expression, MemberExpression};
use oxc_semantic::Scoping;

const GLOBAL_ROOTS: &[&str] = &["globalThis", "window", "self"];

pub(super) use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers as unwrap_expr;

pub(super) fn static_member_name(member: &MemberExpression<'_>) -> Option<String> {
    match member {
        MemberExpression::StaticMemberExpression(static_m) => {
            Some(static_m.property.name.to_string())
        }
        MemberExpression::ComputedMemberExpression(comp) => {
            let Expression::StringLiteral(lit) = unwrap_expr(&comp.expression) else {
                return None;
            };
            Some(no_mistakes_core::ast::js_literal(lit).into_owned())
        }
        MemberExpression::PrivateFieldExpression(_) => None,
    }
}

pub(super) fn resolve_target(
    expr: &Expression<'_>,
    facts: &FileFacts,
    scoping: &Scoping,
    local_aliases: &FxHashMap<SymId, Target>,
) -> Option<Target> {
    let (base, mut path) = peel_member_chain(expr)?;
    let Expression::Identifier(id) = base else {
        return None;
    };
    let reference = scoping.get_reference(id.reference_id());
    let Some(symbol) = reference.symbol_id() else {
        let name = id.name.as_str();
        if name == "arguments" {
            return None;
        }
        if path.is_empty() || !GLOBAL_ROOTS.contains(&name) {
            path.insert(0, name.to_owned());
        }
        return (!path.is_empty()).then(|| Target::Global(path.join(".")));
    };
    let sym_id = symbol.index() as SymId;
    if let Some(alias) = local_aliases.get(&sym_id) {
        // A property on a local value alias needs the binding's flow facts.
        if matches!(alias, Target::Local(_)) && !path.is_empty() {
            return None;
        }
        return Some(super::module::append_member(alias.clone(), &path));
    }
    if scoping.symbol_scope_id(symbol) == scoping.root_scope_id() {
        let name = scoping.symbol_name(symbol);
        if let Some((specifier, imported)) = facts.imports.get(name) {
            return Some(target_from_import(specifier, imported, path));
        }
        return Some(Target::ModuleLocal {
            name: name.to_owned(),
            member_path: path,
        });
    }
    path.is_empty().then_some(Target::Local(sym_id))
}

pub(super) fn peel_member_chain<'a>(
    mut expr: &'a Expression<'a>,
) -> Option<(&'a Expression<'a>, Vec<String>)> {
    let mut parts = Vec::new();
    loop {
        expr = unwrap_expr(expr);
        match expr {
            Expression::StaticMemberExpression(member) => {
                parts.push(member.property.name.to_string());
                expr = &member.object;
            }
            Expression::ComputedMemberExpression(comp) => {
                let Expression::StringLiteral(lit) = unwrap_expr(&comp.expression) else {
                    return None;
                };
                parts.push(no_mistakes_core::ast::js_literal(lit).into_owned());
                expr = &comp.object;
            }
            Expression::ChainExpression(chain) => {
                expr = match &chain.expression {
                    oxc_ast::ast::ChainElement::CallExpression(_) => return None,
                    oxc_ast::ast::ChainElement::TSNonNullExpression(non_null) => {
                        &non_null.expression
                    }
                    other => {
                        let member = other.as_member_expression()?;
                        parts.push(static_member_name(member)?);
                        member.object()
                    }
                };
            }
            _ => {
                parts.reverse();
                return Some((expr, parts));
            }
        }
    }
}

pub(super) fn target_from_import(specifier: &str, imported: &str, mut path: Vec<String>) -> Target {
    if imported == "*" {
        if let Some(first) = path.first().cloned() {
            path.remove(0);
            return Target::Import {
                specifier: specifier.to_owned(),
                imported: first,
                member_path: path,
            };
        }
    }
    Target::Import {
        specifier: specifier.to_owned(),
        imported: imported.to_owned(),
        member_path: path,
    }
}

pub(super) fn is_reassigned(scoping: &Scoping, sym: oxc_semantic::SymbolId) -> bool {
    scoping
        .get_resolved_references(sym)
        .any(oxc_semantic::Reference::is_write)
}

pub(super) fn ident_symbol(scoping: &Scoping, expr: &Expression<'_>) -> Option<SymId> {
    let Expression::Identifier(id) = unwrap_expr(expr) else {
        return None;
    };
    scoping
        .get_reference(id.reference_id())
        .symbol_id()
        .map(|sym| sym.index() as SymId)
}

pub(super) fn is_unbound_arguments(scoping: &Scoping, expr: &Expression<'_>) -> bool {
    matches!(unwrap_expr(expr), Expression::Identifier(id) if id.name == "arguments" && scoping.get_reference(id.reference_id()).symbol_id().is_none())
}

pub(super) fn arguments_index(
    scoping: &Scoping,
    object: &Expression<'_>,
    value: f64,
) -> Option<usize> {
    (is_unbound_arguments(scoping, object)
        && value.is_finite()
        && value >= 0.0
        && value.fract() == 0.0)
        .then_some(value as usize)
}

pub(super) fn literal_fact(expr: &Expression<'_>) -> super::super::facts::ExprFact {
    use super::super::facts::ExprFact;
    let truthy = match expr {
        Expression::NullLiteral(_) => return ExprFact::Null,
        Expression::StringLiteral(lit) => !lit.value.is_empty(),
        Expression::NumericLiteral(lit) => lit.value != 0.0,
        Expression::BooleanLiteral(lit) => lit.value,
        _ => return ExprFact::Unknown,
    };
    if truthy {
        ExprFact::Defined
    } else {
        ExprFact::Falsy
    }
}
