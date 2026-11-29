use rustpython_parser::ast::{Alias, Expr};
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
pub(super) enum Binding {
    Psycopg,
    Connect,
    Connection,
    Cursor,
    Transaction,
}

pub(super) fn assign(
    names: &mut BTreeMap<String, Binding>,
    target: &Expr,
    binding: Option<Binding>,
) {
    let Expr::Name(name) = target else {
        names.clear();
        return;
    };
    let local = name.id.as_str();
    names.remove(local);
    if let Some(binding) = binding {
        names.insert(local.to_owned(), binding);
    }
}

pub(super) fn import(
    names: &mut BTreeMap<String, Binding>,
    aliases: &[Alias],
    from_import: bool,
    from_psycopg: bool,
) {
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
            (true, true, "connect") => Binding::Connect,
            _ => continue,
        };
        names.insert(local.to_owned(), binding);
    }
}

pub(super) fn resolve(expression: &Expr, names: &BTreeMap<String, Binding>) -> Option<Binding> {
    match expression {
        Expr::Name(name) => names.get(name.id.as_str()).copied(),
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
