//! Shared Python scope-flow, capture, and binding-invalidation helpers.
mod expr_kind;
#[cfg(test)]
mod tests;
mod walrus;

pub use expr_kind::{as_comprehension, classify_expr, visit_defaults, ExprKind};
pub use walrus::{apply_walrus, collect_target_names, collect_walrus};

use ruff_python_ast::{Expr, Parameters, Pattern, Stmt};
use std::collections::{BTreeMap, BTreeSet, HashSet};

pub fn hide_params<T>(params: &Parameters, scope: &mut BTreeMap<String, T>) {
    for p in params
        .posonlyargs
        .iter()
        .chain(&params.args)
        .chain(&params.kwonlyargs)
    {
        scope.remove(p.parameter.name.as_str());
    }
    params.vararg.iter().chain(&params.kwarg).for_each(|p| {
        scope.remove(p.name.as_str());
    });
}

pub fn hide_target<T>(target: &Expr, scope: &mut BTreeMap<String, T>) {
    match target {
        Expr::Name(name) => {
            scope.remove(name.id.as_str());
        }
        Expr::Tuple(tuple) => tuple.elts.iter().for_each(|e| hide_target(e, scope)),
        Expr::List(list) => list.elts.iter().for_each(|e| hide_target(e, scope)),
        Expr::Starred(starred) => hide_target(&starred.value, scope),
        _ => {}
    }
}

pub fn collect_pattern_names(pattern: &Pattern, out: &mut HashSet<String>) {
    let mut push = |n: &Option<ruff_python_ast::Identifier>| {
        if let Some(id) = n {
            out.insert(id.to_string());
        }
    };
    match pattern {
        Pattern::MatchAs(p) => {
            push(&p.name);
            p.pattern.iter().for_each(|s| collect_pattern_names(s, out));
        }
        Pattern::MatchStar(p) => push(&p.name),
        Pattern::MatchMapping(p) => {
            push(&p.rest);
            p.patterns
                .iter()
                .for_each(|s| collect_pattern_names(s, out));
        }
        Pattern::MatchSequence(p) => p
            .patterns
            .iter()
            .for_each(|s| collect_pattern_names(s, out)),
        Pattern::MatchOr(p) => p
            .patterns
            .iter()
            .for_each(|s| collect_pattern_names(s, out)),
        Pattern::MatchClass(p) => p
            .arguments
            .patterns
            .iter()
            .chain(p.arguments.keywords.iter().map(|k| &k.pattern))
            .for_each(|s| collect_pattern_names(s, out)),
        Pattern::MatchValue(_) | Pattern::MatchSingleton(_) => {}
    }
}

pub fn hide_pattern<T>(pattern: &Pattern, scope: &mut BTreeMap<String, T>) {
    let mut names = HashSet::new();
    collect_pattern_names(pattern, &mut names);
    scope.retain(|key, _| !names.contains(key.as_str()));
}

pub fn is_irrefutable_pattern(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::MatchAs(p) => p.pattern.as_deref().is_none_or(is_irrefutable_pattern),
        Pattern::MatchOr(p) => p.patterns.iter().any(is_irrefutable_pattern),
        Pattern::MatchValue(_)
        | Pattern::MatchSingleton(_)
        | Pattern::MatchSequence(_)
        | Pattern::MatchMapping(_)
        | Pattern::MatchClass(_)
        | Pattern::MatchStar(_) => false,
    }
}

pub fn is_non_empty_iter(expr: &Expr) -> bool {
    match expr {
        Expr::List(l) => l.elts.iter().any(|e| !matches!(e, Expr::Starred(_))),
        Expr::Tuple(t) => t.elts.iter().any(|e| !matches!(e, Expr::Starred(_))),
        Expr::Set(s) => s.elts.iter().any(|e| !matches!(e, Expr::Starred(_))),
        Expr::Dict(d) => d.items.iter().any(|i| i.key.is_some()),
        Expr::StringLiteral(s) => !s.value.is_empty(),
        Expr::BytesLiteral(b) => !b.value.is_empty(),
        _ => false,
    }
}

pub fn contains_break(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|stmt| match stmt {
        Stmt::Break(_) => true,
        Stmt::If(n) => {
            contains_break(&n.body) || n.elif_else_clauses.iter().any(|c| contains_break(&c.body))
        }
        Stmt::With(n) => contains_break(&n.body),
        Stmt::Try(n) => {
            contains_break(&n.body)
                || contains_break(&n.orelse)
                || contains_break(&n.finalbody)
                || n.handlers.iter().any(|h| {
                    let ruff_python_ast::ExceptHandler::ExceptHandler(inner) = h;
                    contains_break(&inner.body)
                })
        }
        Stmt::Match(n) => n.cases.iter().any(|c| contains_break(&c.body)),
        Stmt::For(_)
        | Stmt::While(_)
        | Stmt::FunctionDef(_)
        | Stmt::ClassDef(_)
        | Stmt::Return(_)
        | Stmt::Delete(_)
        | Stmt::TypeAlias(_)
        | Stmt::Assign(_)
        | Stmt::AugAssign(_)
        | Stmt::AnnAssign(_)
        | Stmt::Raise(_)
        | Stmt::Assert(_)
        | Stmt::Import(_)
        | Stmt::ImportFrom(_)
        | Stmt::Global(_)
        | Stmt::Nonlocal(_)
        | Stmt::Expr(_)
        | Stmt::Pass(_)
        | Stmt::Continue(_)
        | Stmt::IpyEscapeCommand(_) => false,
    })
}

pub trait ScopeBinding: Clone + PartialEq {
    fn to_uncertain(&self) -> Self;
    fn combine_uncertain(self, other: Self) -> Self;
    fn merge_definite(&self, other: &Self) -> Option<Self> {
        (self == other).then(|| self.clone())
    }
}

pub fn merge_scopes<B: ScopeBinding>(paths: &[BTreeMap<String, B>]) -> BTreeMap<String, B> {
    let mut keys = BTreeSet::new();
    paths
        .iter()
        .for_each(|p| keys.extend(p.keys().map(String::as_str)));
    let (mut merged, Some((first, rest))) = (BTreeMap::new(), paths.split_first()) else {
        return BTreeMap::new();
    };
    for key in keys {
        let definite = first.get(key).and_then(|head| {
            rest.iter().try_fold(head.clone(), |acc, path| {
                path.get(key).and_then(|b| acc.merge_definite(b))
            })
        });
        if let Some(binding) = definite {
            merged.insert(key.to_owned(), binding);
        } else if let Some(combined) = paths
            .iter()
            .filter_map(|path| path.get(key))
            .map(ScopeBinding::to_uncertain)
            .reduce(ScopeBinding::combine_uncertain)
        {
            merged.insert(key.to_owned(), combined);
        }
    }
    merged
}

pub fn visit_target_subexprs<'a>(target: &'a Expr, visit: &mut impl FnMut(&'a Expr)) {
    match target {
        Expr::Attribute(a) => visit(&a.value),
        Expr::Subscript(s) => {
            visit(&s.value);
            visit(&s.slice);
        }
        Expr::Tuple(t) => t.elts.iter().for_each(|e| visit_target_subexprs(e, visit)),
        Expr::List(l) => l.elts.iter().for_each(|e| visit_target_subexprs(e, visit)),
        Expr::Starred(s) => visit_target_subexprs(&s.value, visit),
        _ => {}
    }
}
