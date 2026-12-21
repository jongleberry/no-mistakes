//! Same-file helper summary collection for native held-client flow.
use super::super::model::{CallIr, FuncIr, StmtIr};
use super::calls::resolve_call_arg;
use super::state::{HelperSummary, ParamKey};
use std::collections::{BTreeMap, BTreeSet};

type AliasMap = BTreeMap<String, BTreeSet<ParamKey>>;

pub(super) fn summarize_helpers(
    funcs: &[FuncIr],
    module_pools: &BTreeSet<String>,
) -> BTreeMap<String, HelperSummary> {
    let mut map: BTreeMap<String, HelperSummary> = BTreeMap::new();
    for _ in 0..4 {
        let mut next: BTreeMap<String, HelperSummary> = BTreeMap::new();
        for func in funcs {
            let mut aliases = AliasMap::new();
            for name in module_pools {
                if !func.shadowed_params.contains(name) {
                    aliases.insert(
                        name.clone(),
                        BTreeSet::from([ParamKey::Global(name.clone())]),
                    );
                }
            }
            for (name, pos) in &func.pool_params {
                let key = match pos {
                    Some(i) => ParamKey::Pos(*i, name.clone()),
                    None => ParamKey::KwOnly(name.clone()),
                };
                aliases.insert(name.clone(), BTreeSet::from([key]));
            }
            let mut summary = HelperSummary::default();
            let mut held = BTreeSet::new();
            collect_summary(&func.body, &mut aliases, &mut held, &map, &mut summary);
            next.entry(func.name.clone())
                .or_default()
                .merge_from(summary);
        }
        if next == map {
            break;
        }
        map = next;
    }
    map
}

fn collect_summary(
    stmts: &[StmtIr],
    aliases: &mut AliasMap,
    held: &mut BTreeSet<ParamKey>,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) {
    for stmt in stmts {
        match stmt {
            StmtIr::Copy { binding, source } => {
                if let Some(keys) = aliases.get(source).cloned() {
                    aliases.insert(binding.clone(), keys);
                } else {
                    aliases.remove(binding);
                }
            }
            StmtIr::Clobber { binding }
            | StmtIr::NewPool { binding }
            | StmtIr::OpaquePool { binding }
            | StmtIr::UncertainPool { binding }
            | StmtIr::NonPool { binding } => {
                aliases.remove(binding);
            }
            StmtIr::Acquire { pool, binding, .. } => {
                record_pool_use(pool, aliases, held, out, true);
                if let Some(b) = binding {
                    aliases.remove(b);
                }
            }
            StmtIr::PoolQuery { pool, .. } => {
                record_pool_use(pool, aliases, held, out, false);
            }
            StmtIr::ScopedAcquire { pool, body, .. } => {
                record_pool_use(pool, aliases, held, out, false);
                let mut inner_held = held.clone();
                if let Some(keys) = aliases.get(pool) {
                    inner_held.extend(keys.iter().cloned());
                }
                collect_summary(body, aliases, &mut inner_held, known, out);
            }
            StmtIr::Block { body, .. } | StmtIr::Loop { body } => {
                collect_summary(body, aliases, held, known, out);
            }
            StmtIr::Branch { arms, .. } => {
                let (base_a, base_h) = (aliases.clone(), held.clone());
                for arm in arms {
                    let (mut a, mut h) = (base_a.clone(), base_h.clone());
                    collect_summary(arm, &mut a, &mut h, known, out);
                    merge_aliases(aliases, a);
                    held.extend(h);
                }
            }
            StmtIr::Try {
                body,
                handlers,
                else_body,
                finally_body,
            } => {
                let (entry_a, entry_h) = (aliases.clone(), held.clone());
                collect_summary(body, aliases, held, known, out);
                let (catch_a, catch_h) = (aliases.clone(), held.clone());
                collect_summary(else_body, aliases, held, known, out);
                for handler in handlers {
                    let (mut a, mut h) = (catch_a.clone(), catch_h.clone());
                    merge_aliases(&mut a, entry_a.clone());
                    h.extend(entry_h.iter().cloned());
                    collect_summary(handler, &mut a, &mut h, known, out);
                    merge_aliases(aliases, a);
                    held.extend(h);
                }
                collect_summary(finally_body, aliases, held, known, out);
            }
            StmtIr::Call(call) => summarize_call(call, aliases, held, known, out),
            StmtIr::Release { .. } | StmtIr::DeferRelease { .. } | StmtIr::Return => {}
        }
    }
}

fn record_pool_use(
    pool: &str,
    aliases: &AliasMap,
    held: &mut BTreeSet<ParamKey>,
    out: &mut HelperSummary,
    acquires: bool,
) {
    let Some(keys) = aliases.get(pool) else {
        return;
    };
    record_keys(keys, held, out);
    if acquires {
        held.extend(keys.iter().cloned());
    }
}

fn record_keys(keys: &BTreeSet<ParamKey>, held: &BTreeSet<ParamKey>, out: &mut HelperSummary) {
    for key in keys {
        out.pool_params.insert(key.clone());
        for h in held {
            out.internal_pool_pairs.insert((h.clone(), key.clone()));
        }
    }
}

fn summarize_call(
    call: &CallIr,
    aliases: &AliasMap,
    held: &BTreeSet<ParamKey>,
    known: &BTreeMap<String, HelperSummary>,
    out: &mut HelperSummary,
) {
    extend_unique(&mut out.external_modules, &call.external_modules);
    let Some(name) = &call.local_name else {
        return;
    };
    let Some(callee) = known.get(name) else {
        if call.external_modules.is_empty() {
            out.has_unresolved = true;
        }
        return;
    };
    for key in &callee.pool_params {
        if let Some(pkeys) = resolve_call_arg(call, key).and_then(|a| aliases.get(a)) {
            record_keys(pkeys, held, out);
        }
    }
    for (k1, k2) in &callee.internal_pool_pairs {
        let p1s = resolve_call_arg(call, k1).and_then(|a| aliases.get(a));
        let p2s = resolve_call_arg(call, k2).and_then(|a| aliases.get(a));
        if let (Some(p1s), Some(p2s)) = (p1s, p2s) {
            for p1 in p1s {
                for p2 in p2s {
                    out.internal_pool_pairs.insert((p1.clone(), p2.clone()));
                }
            }
        }
    }
    extend_unique(&mut out.external_modules, &callee.external_modules);
    out.has_unresolved |= callee.has_unresolved;
}

fn extend_unique(dst: &mut Vec<String>, items: &[String]) {
    for item in items {
        if !dst.contains(item) {
            dst.push(item.clone());
        }
    }
}

fn merge_aliases(dst: &mut AliasMap, src: AliasMap) {
    for (k, v) in src {
        dst.entry(k).or_default().extend(v);
    }
}
