//! Direct import classification for selecting shared Phase-1 prefix modules.

use super::shared::SharedModules;
use super::{FileNavigation, NavigationModules, MODULE};
use crate::navigation::ir::{entries, Expr, ExprId};
use no_mistakes_ts_facts::fx::{fx_set, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) fn direct_imports(
    spec: &Path,
    shared: &SharedModules<'_>,
) -> (FxHashSet<PathBuf>, FxHashSet<PathBuf>) {
    let Some(facts) = shared.facts(spec) else {
        return (fx_set(), fx_set());
    };
    let (mut guaranteed, mut other) = (fx_set(), fx_set());
    for specifier in guaranteed_module_specifiers(&facts) {
        if !matches!(specifier.as_str(), "@playwright/test" | "playwright/test") {
            if let Some(target) = shared.resolve(&specifier, spec) {
                guaranteed.insert(target);
            }
        }
    }
    for expr in &facts.expressions {
        let (Expr::Import(specifier, _) | Expr::Namespace(specifier)) = *expr else {
            continue;
        };
        let spec_text = facts.text(specifier);
        if !matches!(spec_text, "@playwright/test" | "playwright/test") {
            if let Some(target) = shared.resolve(spec_text, spec) {
                if !guaranteed.contains(&target) {
                    other.insert(target);
                }
            }
        }
    }
    (guaranteed, other)
}

/// Specifiers referenced directly by `MODULE` effects (including through
/// variable definitions) without entering a function or class body, plus
/// `side_effect_imports`.
fn guaranteed_module_specifiers(facts: &FileNavigation) -> FxHashSet<String> {
    let mut specifiers = fx_set();
    for specifier in &facts.side_effect_imports {
        specifiers.insert(facts.text(*specifier).to_owned());
    }
    let mut stack: Vec<ExprId> = entries(&facts.effects, MODULE).collect();
    let (mut seen, mut seen_vars) = (fx_set(), fx_set());
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        match facts.expressions[id as usize] {
            Expr::Import(specifier, _) | Expr::Namespace(specifier) => {
                specifiers.insert(facts.text(specifier).to_owned());
            }
            Expr::Variable(var) => {
                if seen_vars.insert(var) {
                    stack.extend(entries(&facts.definitions, var));
                }
            }
            Expr::Call(callee, args) | Expr::New(callee, args) => {
                stack.push(callee);
                stack.extend(facts.list(args).iter().copied());
            }
            Expr::Member(obj, _)
            | Expr::Spread(obj)
            | Expr::Elements(obj)
            | Expr::Typed(obj, _) => {
                stack.push(obj);
            }
            Expr::Index(obj, idx) | Expr::Logical(_, obj, idx) | Expr::Default(obj, idx) => {
                stack.extend([obj, idx]);
            }
            Expr::Assign(obj, _, value) => stack.extend([obj, value]),
            Expr::Concat(list) | Expr::Array(list) | Expr::Union(list) => {
                stack.extend(facts.list(list).iter().copied());
            }
            _ => {}
        }
    }
    specifiers
}
