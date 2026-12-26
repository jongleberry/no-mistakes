use super::NavigationModules;
use crate::navigation::ir::{entries, Expr, ExprId, FileNavigation, MODULE};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(super) fn collect_spec_imports<'a>(
    specs: &[&'a Path],
    modules: &(dyn NavigationModules + Sync),
) -> Vec<(&'a Path, Vec<(PathBuf, bool)>)> {
    specs
        .par_iter()
        .filter_map(|&spec| {
            let facts = modules.facts(spec)?;
            let mut seen = fx_set();
            let mut resolved = Vec::new();
            for specifier in unconditional_specifiers(&facts) {
                if matches!(specifier, "@playwright/test" | "playwright/test") {
                    continue;
                }
                let Some(target) = modules.resolve(specifier, spec) else {
                    continue;
                };
                if target != spec && seen.insert(target.clone()) {
                    let run_auto = has_direct_test_run_and_no_use(&facts, specifier);
                    resolved.push((target, run_auto));
                }
            }
            (!resolved.is_empty()).then_some((spec, resolved))
        })
        .collect()
}

pub(super) fn select_base_candidates(
    spec_imports: &[(&Path, Vec<(PathBuf, bool)>)],
    max_shared_bases: usize,
) -> Vec<(PathBuf, usize)> {
    let mut counts: FxHashMap<PathBuf, usize> = fx_map();
    for (_, targets) in spec_imports {
        for (target, _) in targets {
            *counts.entry(target.clone()).or_default() += 1;
        }
    }
    let mut candidates: Vec<(PathBuf, usize)> =
        counts.into_iter().filter(|(_, c)| *c >= 2).collect();
    candidates.sort_by(|l, r| r.1.cmp(&l.1).then_with(|| l.0.cmp(&r.0)));
    candidates.truncate(max_shared_bases);
    candidates
}

pub(super) fn unconditional_specifiers(facts: &FileNavigation) -> Vec<&str> {
    let mut out = Vec::new();
    for &spec in &facts.side_effect_imports {
        out.push(facts.text(spec));
    }
    let mut visited_expr = fx_set();
    let mut visited_var = fx_set();
    let mut stack: Vec<ExprId> = entries(&facts.effects, MODULE).collect();
    while let Some(id) = stack.pop() {
        if !visited_expr.insert(id) {
            continue;
        }
        match facts.expressions[id as usize] {
            Expr::Import(spec, _) | Expr::Namespace(spec) => out.push(facts.text(spec)),
            Expr::Variable(var) => {
                if visited_var.insert(var) {
                    stack.extend(entries(&facts.definitions, var));
                }
            }
            Expr::Call(callee, args) | Expr::New(callee, args) => {
                stack.push(callee);
                stack.extend_from_slice(facts.list(args));
            }
            Expr::Member(obj, _)
            | Expr::Spread(obj)
            | Expr::Elements(obj)
            | Expr::Typed(obj, _) => {
                stack.push(obj);
            }
            Expr::Index(obj, idx) | Expr::Default(obj, idx) | Expr::Logical(_, obj, idx) => {
                stack.push(obj);
                stack.push(idx);
            }
            Expr::Assign(obj, _, val) => {
                stack.push(obj);
                stack.push(val);
            }
            Expr::Union(items) | Expr::Concat(items) => {
                stack.extend_from_slice(facts.list(items));
            }
            _ => {}
        }
    }
    out
}

pub(super) fn has_direct_test_run_and_no_use(facts: &FileNavigation, test_specifier: &str) -> bool {
    if facts
        .expressions
        .iter()
        .any(|expr| matches!(expr, Expr::Member(_, name) if facts.text(*name) == "use"))
    {
        return false;
    }
    let is_imported_test = |id: ExprId| match facts.expressions[id as usize] {
        Expr::Variable(var) => entries(&facts.definitions, var).any(|def| {
            matches!(
                facts.expressions[def as usize],
                Expr::Import(spec, imported)
                    if facts.text(spec) == test_specifier && facts.text(imported) == "test"
            )
        }),
        _ => false,
    };
    entries(&facts.effects, MODULE).any(|effect| match facts.expressions[effect as usize] {
        Expr::Call(callee, _) => match facts.expressions[callee as usize] {
            Expr::Member(obj, member) => {
                is_imported_test(obj)
                    && matches!(
                        facts.text(member),
                        "only"
                            | "describe"
                            | "step"
                            | "beforeEach"
                            | "beforeAll"
                            | "serial"
                            | "parallel"
                            | "fail"
                            | "slow"
                    )
            }
            _ => is_imported_test(callee),
        },
        _ => false,
    })
}
