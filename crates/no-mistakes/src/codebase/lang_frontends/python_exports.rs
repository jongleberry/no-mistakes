//! An explicit __all__ restricts star imports only. A computed list cannot
//! establish either that a name is exported or that an older binding survives.
use super::{Modules, Names};
use ruff_python_ast::{Expr, Stmt};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) enum Exports {
    #[default]
    Public,
    Known(BTreeSet<String>),
    Unknown,
}

fn is_all(target: &Expr) -> bool {
    matches!(target, Expr::Name(name) if name.id.as_str() == "__all__")
}

pub(super) fn elements(expr: &Expr) -> Option<&[Expr]> {
    match expr {
        Expr::List(list) => Some(&list.elts),
        Expr::Tuple(tuple) => Some(&tuple.elts),
        _ => None,
    }
}

// Unpacking is positional only when neither side has starred elements.
fn assigned(target: &Expr, value: Option<&Expr>) -> Option<Exports> {
    if is_all(target) {
        return Some(
            value
                .and_then(literal)
                .map_or(Exports::Unknown, Exports::Known),
        );
    }
    if let Expr::Starred(star) = target {
        return assigned(&star.value, None);
    }
    let targets = elements(target)?;
    let values = value.and_then(elements).filter(|values| {
        targets.len() == values.len()
            && !targets
                .iter()
                .chain(*values)
                .any(|item| matches!(item, Expr::Starred(_)))
    });
    targets
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, item)| assigned(item, values.and_then(|items| items.get(i))))
}

fn literal(value: &Expr) -> Option<BTreeSet<String>> {
    elements(value)?
        .iter()
        .map(|expr| match expr {
            Expr::StringLiteral(name) => Some(name.value.to_str().to_owned()),
            _ => None,
        })
        .collect()
}

impl Exports {
    pub(super) fn loop_target(&mut self, target: &Expr) {
        if let Some(policy) = assigned(target, None) {
            *self = policy;
        }
    }

    pub(super) fn statement(&mut self, stmt: &Stmt) {
        let value = match stmt {
            Stmt::Delete(delete) if delete.targets.iter().any(is_all) => {
                *self = Self::Public;
                return;
            }
            Stmt::Assign(assign) => {
                if let Some(policy) = assign
                    .targets
                    .iter()
                    .rev()
                    .find_map(|target| assigned(target, Some(&assign.value)))
                {
                    *self = policy;
                }
                return;
            }
            Stmt::AnnAssign(assign) if is_all(&assign.target) => assign.value.as_deref(),
            Stmt::AugAssign(assign) if is_all(&assign.target) => {
                *self = Self::Unknown;
                return;
            }
            _ => return,
        };
        if let Some(expr) = value {
            *self = literal(expr).map_or(Self::Unknown, Self::Known);
        }
    }

    pub(super) fn mutation(&mut self, expr: &Expr) {
        if let Expr::Named(named) = expr {
            if is_all(&named.target) {
                *self = literal(&named.value).map_or(Self::Unknown, Self::Known);
            }
        }
        let mutated = match expr {
            Expr::Call(call) => matches!(&*call.func, Expr::Attribute(attr) if is_all(&attr.value)),
            Expr::Subscript(sub) => !sub.ctx.is_load() && is_all(&sub.value),
            _ => false,
        };
        if mutated {
            *self = Self::Unknown;
        }
    }

    pub(super) fn includes(&self, name: &str) -> Option<bool> {
        match self {
            Self::Public => Some(!name.starts_with('_')),
            Self::Known(names) => Some(names.contains(name)),
            Self::Unknown => None,
        }
    }
}

pub(super) fn gaps(
    facts: &super::LangFactMap,
    names: &BTreeMap<PathBuf, Names>,
    modules: &Modules,
    gaps: &mut Vec<(PathBuf, String)>,
) {
    let mut reported = BTreeSet::new();
    for (path, scope) in names {
        if scope.incomplete_calls {
            gaps.push((
                path.clone(),
                "Cannot establish global bindings after deeply nested or repeated Python calls."
                    .into(),
            ));
        }
        for name in &scope.uncertain {
            gaps.push((path.clone(), format!("Conditional imports do not establish a single binding for `{name}`. No reference was inferred from that binding.")));
        }
        for star in &scope.stars {
            let Some(target) = super::imported_file(facts, modules, names, path, star)
                .filter(|target| names.contains_key(*target))
            else {
                gaps.push((
                    path.clone(),
                    format!("Cannot resolve star import from `{star}`. Use explicit imports."),
                ));
                continue;
            };
            if names
                .get(target)
                .is_some_and(|file| matches!(file.exports, Exports::Unknown))
                && reported.insert(target)
            {
                gaps.push((path.clone(), format!("Cannot determine the names exported by `{star}` through its computed __all__. Use explicit imports.")));
            }
        }
    }
}
