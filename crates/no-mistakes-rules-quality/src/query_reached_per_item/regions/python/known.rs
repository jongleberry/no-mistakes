//! Only direct, unique bindings establish an import or a built-in receiver.
//! An inner binding, a wildcard or a reassignment invalidates the proof.
use super::{Expr, PythonVisitor, Stmt};
use crate::query_reached_per_item::regions::Target;
use ruff_python_ast::ExprCall;
use std::collections::HashMap;

pub(super) enum Binding {
    Other,
    Imported(String),
    Literal(&'static str),
    Constructor(&'static str),
}
pub(super) type Scope = HashMap<String, Binding>;

pub(super) fn scope(body: &[Stmt], names: &[String], functions: &[String]) -> Scope {
    let mut counts = HashMap::<&str, usize>::new();
    for name in names.iter().chain(functions) {
        *counts.entry(name).or_default() += 1;
    }
    let mut map: Scope = counts
        .keys()
        .map(|name| ((*name).to_owned(), Binding::Other))
        .collect();
    for stmt in body {
        match stmt {
            Stmt::ImportFrom(import) if import.level == 0 => {
                let Some(module) = &import.module else {
                    continue;
                };
                for alias in &import.names {
                    let name = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
                    if name != "*" && counts.get(name) == Some(&1) {
                        map.insert(
                            name.to_owned(),
                            Binding::Imported(format!("{module}.{}", alias.name)),
                        );
                    }
                }
            }
            Stmt::Assign(assign) => {
                if let [Expr::Name(name)] = assign.targets.as_slice() {
                    bind(&mut map, &counts, name.id.as_str(), &assign.value);
                }
            }
            Stmt::AnnAssign(assign) => {
                if let (Expr::Name(name), Some(value)) = (&*assign.target, &assign.value) {
                    bind(&mut map, &counts, name.id.as_str(), value);
                }
            }
            _ => {}
        }
    }
    map
}

fn bind(map: &mut Scope, counts: &HashMap<&str, usize>, name: &str, value: &Expr) {
    if counts.get(name) != Some(&1) {
        return;
    }
    if let Some(kind) = literal(value) {
        map.insert(name.to_owned(), Binding::Literal(kind));
    } else if let Some(kind) = constructor(value) {
        map.insert(name.to_owned(), Binding::Constructor(kind));
    }
}

fn constructor(expr: &Expr) -> Option<&'static str> {
    let Expr::Call(call) = expr else { return None };
    let Expr::Name(name) = &*call.func else {
        return None;
    };
    ["list", "dict", "set", "str"]
        .into_iter()
        .find(|kind| *kind == name.id.as_str())
}

fn literal(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::List(_) | Expr::ListComp(_) => Some("list"),
        Expr::Dict(_) | Expr::DictComp(_) => Some("dict"),
        Expr::Set(_) | Expr::SetComp(_) => Some("set"),
        Expr::StringLiteral(_) | Expr::FString(_) => Some("str"),
        _ => None,
    }
}

impl PythonVisitor {
    pub(super) fn binding(&self, name: &str) -> Option<&Binding> {
        if self.temporary_shadows.iter().any(|v| v == name) {
            return Some(&Binding::Other);
        }
        self.known
            .iter()
            .rev()
            .find_map(|scope| scope.get("*").or_else(|| scope.get(name)))
    }

    pub(super) fn ordinary_call(
        &mut self,
        call: &ExprCall,
        callee: &str,
        line: u32,
        awaited: bool,
    ) {
        let mut resolved = None;
        match &*call.func {
            Expr::Name(name) => match self.binding(name.id.as_str()) {
                None if super::builtins::function(callee) => return,
                Some(Binding::Imported(path)) => resolved = Some(Target::named(path)),
                _ => {}
            },
            Expr::Attribute(attr) => {
                let kind = match &*attr.value {
                    Expr::Name(name) => match self.binding(name.id.as_str()) {
                        Some(Binding::Literal(kind)) => Some(*kind),
                        Some(Binding::Constructor(kind)) if self.binding(kind).is_none() => {
                            Some(*kind)
                        }
                        _ => None,
                    },
                    expr => literal(expr)
                        .or_else(|| constructor(expr).filter(|kind| self.binding(kind).is_none())),
                };
                if kind.is_some_and(|kind| super::builtins::method(kind, attr.attr.as_str())) {
                    return;
                }
            }
            _ => {}
        }
        self.record_call(callee, line, resolved, awaited);
    }
}
