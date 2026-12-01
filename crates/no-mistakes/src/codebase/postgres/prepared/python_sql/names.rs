use ruff_python_ast::{Alias, Expr};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

pub(super) type Scope = BTreeMap<String, (Binding, u32)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    Psycopg,
    Connect,
    Connection,
    Cursor,
    Transaction,
}

pub(super) fn assign(names: &mut Scope, target: &Expr, binding: Option<Binding>) {
    let Expr::Name(name) = target else {
        match target {
            Expr::Tuple(_) | Expr::List(_) | Expr::Starred(_) => hide_target(names, target),
            Expr::Attribute(_) | Expr::Subscript(_) if !writes_tracked_object(target, names) => {}
            _ => names.clear(),
        }
        return;
    };
    let local = name.id.as_str();
    names.remove(local);
    if let Some(binding) = binding {
        names.insert(local.to_owned(), (binding, target.range().start().to_u32()));
    }
}

fn writes_tracked_object(mut target: &Expr, names: &Scope) -> bool {
    loop {
        target = match target {
            Expr::Attribute(attribute) => &attribute.value,
            Expr::Subscript(subscript) => &subscript.value,
            _ => return false,
        };
        if resolve(target, names).is_some() {
            return true;
        }
    }
}

pub(super) fn retain_factories(names: &mut Scope) {
    names.retain(|_, (binding, _)| matches!(binding, Binding::Psycopg | Binding::Connect));
}

pub(super) fn import(names: &mut Scope, aliases: &[Alias], from_import: bool, from_psycopg: bool) {
    for alias in aliases {
        let original = alias.name.as_str();
        if original == "*" {
            names.clear();
            continue;
        }
        let local = alias.asname.as_ref().map_or_else(
            || original.split('.').next().unwrap_or(original),
            |name| name.as_str(),
        );
        names.remove(local);
        let binding = match (from_import, from_psycopg, original) {
            (false, _, "psycopg") => Binding::Psycopg,
            (false, _, _) if alias.asname.is_none() && local == "psycopg" => Binding::Psycopg,
            (true, true, "connect") => Binding::Connect,
            _ => continue,
        };
        names.insert(local.to_owned(), (binding, alias.range.start().to_u32()));
    }
}

pub(super) fn resolve(expression: &Expr, names: &Scope) -> Option<Binding> {
    match expression {
        Expr::Name(name) => names.get(name.id.as_str()).map(|&(kind, _)| kind),
        Expr::Attribute(attr) if attr.attr.as_str() == "connect" => {
            match resolve(&attr.value, names)? {
                Binding::Psycopg => Some(Binding::Connect),
                _ => None,
            }
        }
        Expr::Call(call) => {
            if matches!(resolve(&call.func, names), Some(Binding::Connect)) {
                return Some(Binding::Connection);
            }
            let Expr::Attribute(attr) = call.func.as_ref() else {
                return None;
            };
            if !matches!(resolve(&attr.value, names), Some(Binding::Connection)) {
                return None;
            }
            match attr.attr.as_str() {
                "cursor" => Some(Binding::Cursor),
                "transaction" => Some(Binding::Transaction),
                _ => None,
            }
        }
        _ => None,
    }
}

pub(super) fn hide_target(names: &mut Scope, target: &Expr) {
    match target {
        Expr::Tuple(tuple) => tuple
            .elts
            .iter()
            .for_each(|target| hide_target(names, target)),
        Expr::List(list) => list
            .elts
            .iter()
            .for_each(|target| hide_target(names, target)),
        Expr::Starred(starred) => hide_target(names, &starred.value),
        _ => assign(names, target, None),
    }
}
