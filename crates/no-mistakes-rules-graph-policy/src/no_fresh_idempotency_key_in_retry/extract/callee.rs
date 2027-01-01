//! Binding-resolved callee and member-path extraction using OXC `Scoping`.

use super::super::facts::{FileFacts, SymId, Target};
use no_mistakes_core::fx::FxHashMap;
use oxc_ast::ast::{Expression, MemberExpression};
use oxc_semantic::Scoping;

const GLOBAL_ROOTS: &[&str] = &["globalThis", "window", "self"];

pub(super) fn unwrap_expr<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        expr = expr.without_parentheses();
        match expr {
            Expression::TSAsExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            Expression::TSNonNullExpression(inner) => expr = &inner.expression,
            Expression::TSTypeAssertion(inner) => expr = &inner.expression,
            Expression::TSInstantiationExpression(inner) => expr = &inner.expression,
            _ => break,
        }
    }
    expr
}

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

pub(super) fn raw_module_target(expr: &Expression<'_>, facts: &FileFacts) -> Option<Target> {
    let (base, mut path) = peel_member_chain(expr)?;
    let Expression::Identifier(id) = base else {
        return None;
    };
    let name = id.name.as_str();
    if let Some((specifier, imported)) = facts.imports.get(name) {
        return Some(target_from_import(specifier, imported, path));
    }
    if facts.module_aliases.contains_key(name) {
        return Some(Target::ModuleLocal {
            name: name.to_owned(),
            member_path: path,
        });
    }
    if !path.is_empty() && GLOBAL_ROOTS.contains(&name) {
        let head = path.remove(0);
        let full = if path.is_empty() {
            head
        } else {
            format!("{head}.{}", path.join("."))
        };
        return Some(Target::Global(full));
    }
    None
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
        if !path.is_empty() && GLOBAL_ROOTS.contains(&name) {
            path.remove(0);
        } else {
            path.insert(0, name.to_owned());
        }
        return (!path.is_empty()).then(|| Target::Global(path.join(".")));
    };
    let sym_id = symbol.index() as SymId;
    if let Some(alias) = local_aliases.get(&sym_id) {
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
    None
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
