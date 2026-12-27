use super::Driver;
use ruff_python_ast::{Alias, Expr, Stmt};
use ruff_text_size::Ranged;
use std::collections::BTreeMap;

pub(super) type Scope = BTreeMap<String, (Binding, u32)>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Binding {
    Module(Driver),
    Connect(Driver),
    Connection(Driver),
    Cursor(Driver),
    Transaction,
}

pub(super) fn module_driver(module: &str) -> Option<Driver> {
    match module {
        "psycopg" => Some(Driver::Psycopg),
        "django.db" => Some(Driver::Django),
        "psycopg2" => Some(Driver::Psycopg2),
        _ => None,
    }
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
    names.retain(|_, (binding, _)| {
        matches!(
            binding,
            Binding::Module(_) | Binding::Connect(_) | Binding::Connection(Driver::Django)
        )
    });
}

pub(super) fn import_statement(names: &mut Scope, stmt: &Stmt) {
    match stmt {
        Stmt::Import(import) => bind_imports(names, &import.names, false, None),
        Stmt::ImportFrom(import) => bind_imports(
            names,
            &import.names,
            true,
            (import.level == 0)
                .then(|| import.module.as_deref().and_then(module_driver))
                .flatten(),
        ),
        _ => {}
    }
}

pub(super) fn alias_name(alias: &Alias) -> &str {
    let original = alias.name.as_str();
    alias.asname.as_ref().map_or_else(
        || original.split('.').next().unwrap_or(original),
        |name| name.as_str(),
    )
}

fn bind_imports(
    names: &mut Scope,
    aliases: &[Alias],
    from_import: bool,
    from_driver: Option<Driver>,
) {
    for alias in aliases {
        let original = alias.name.as_str();
        if original == "*" {
            names.clear();
            continue;
        }
        let local = alias_name(alias);
        names.remove(local);
        let binding = match (from_import, from_driver, original) {
            (true, Some(Driver::Django), "connection") => Binding::Connection(Driver::Django),
            (true, Some(Driver::Django), _) => continue,
            (false, _, "django.db") => continue,
            (false, _, _) => {
                let driver = module_driver(original).or_else(|| {
                    alias
                        .asname
                        .is_none()
                        .then(|| module_driver(local))
                        .flatten()
                });
                let Some(driver) = driver else {
                    continue;
                };
                Binding::Module(driver)
            }
            (true, Some(driver), "connect") => Binding::Connect(driver),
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
                Binding::Module(driver) => Some(Binding::Connect(driver)),
                _ => None,
            }
        }
        Expr::Call(call) => {
            if let Some(Binding::Connect(driver)) = resolve(&call.func, names) {
                return Some(Binding::Connection(driver));
            }
            let Expr::Attribute(attr) = call.func.as_ref() else {
                return None;
            };
            let Binding::Connection(driver) = resolve(&attr.value, names)? else {
                return None;
            };
            match (driver, attr.attr.as_str()) {
                (_, "cursor") => Some(Binding::Cursor(driver)),
                (Driver::Psycopg, "transaction") => Some(Binding::Transaction),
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
