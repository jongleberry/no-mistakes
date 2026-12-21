//! Module-level and imported Python pool seeding for held-client analysis.
use super::super::model::{FuncIr, StmtIr};
use super::exprs::{ident_name, unwrap_await};
use super::nested::is_pool_ctor_expr;
use super::PyCtx;
use ruff_python_ast::{Expr, Stmt};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
struct ModulePools {
    init: Vec<StmtIr>,
    known: BTreeSet<String>,
    candidates: BTreeSet<String>,
    aliases: BTreeMap<String, String>,
}

impl ModulePools {
    fn record_binding(&mut self, target: String, value: Option<&Expr>, is_pool: bool, ctx: &PyCtx) {
        if value.is_some_and(|v| is_pool_ctor_expr(v, ctx)) {
            self.init.push(StmtIr::NewPool {
                binding: target.clone(),
            });
            self.known.insert(target);
            return;
        }
        if let Some(src) = value.and_then(|v| ident_name(unwrap_await(v))) {
            if self.known.contains(&src) {
                self.init.push(StmtIr::Copy {
                    binding: target.clone(),
                    source: src,
                });
                self.known.insert(target);
                return;
            }
            if !is_pool && self.candidates.contains(&src) {
                self.aliases.insert(target.clone(), src);
                self.candidates.insert(target);
                return;
            }
        }
        if is_pool {
            self.init.push(StmtIr::OpaquePool {
                binding: target.clone(),
            });
            self.known.insert(target);
        } else {
            self.candidates.insert(target);
        }
    }

    fn seed_opaque(&mut self, name: &str, visiting: &mut BTreeSet<String>) {
        if self.known.contains(name) {
            return;
        }
        if !visiting.insert(name.to_owned()) {
            self.init.push(StmtIr::UncertainPool {
                binding: name.to_owned(),
            });
            self.known.insert(name.to_owned());
            return;
        }
        if let Some(src) = self.aliases.get(name).cloned() {
            if visiting.contains(&src) {
                self.init.push(StmtIr::UncertainPool {
                    binding: name.to_owned(),
                });
            } else {
                self.seed_opaque(&src, visiting);
                self.init.push(StmtIr::Copy {
                    binding: name.to_owned(),
                    source: src,
                });
            }
            self.known.insert(name.to_owned());
            visiting.remove(name);
            return;
        }
        self.init.push(StmtIr::OpaquePool {
            binding: name.to_owned(),
        });
        self.known.insert(name.to_owned());
        visiting.remove(name);
    }
}

pub(super) fn collect_module_init(suite: &[Stmt], funcs: &[FuncIr], ctx: &PyCtx) -> Vec<StmtIr> {
    let mut pools = ModulePools::default();
    for (local, (module, _)) in &ctx.imported_syms {
        if !matches!(module.as_str(), "psycopg_pool" | "asyncpg") && !ctx.pool_ctors.contains(local)
        {
            pools.candidates.insert(local.clone());
        }
    }
    for stmt in suite {
        match stmt {
            Stmt::Assign(a) => {
                if let Some(target) = a.targets.first().and_then(ident_name) {
                    pools.record_binding(target, Some(&a.value), false, ctx);
                }
            }
            Stmt::AnnAssign(a) => {
                if let Some(target) = ident_name(&a.target) {
                    let is_pool = ctx.is_pool_annotation(&a.annotation);
                    if is_pool {
                        pools.record_binding(target, a.value.as_deref(), true, ctx);
                    } else {
                        pools.init.push(StmtIr::NonPool {
                            binding: target.clone(),
                        });
                        pools.known.insert(target);
                    }
                }
            }
            _ => {}
        }
    }

    let mut used = BTreeSet::new();
    for func in funcs {
        collect_acquired_pools(&func.body, &mut used);
    }
    for name in &used {
        if !pools.known.contains(name)
            && (pools.candidates.contains(name) || is_module_attr(name, ctx))
        {
            let mut visiting = BTreeSet::new();
            pools.seed_opaque(name, &mut visiting);
        }
    }
    pools.init
}

fn is_module_attr(name: &str, ctx: &PyCtx) -> bool {
    let Some((base, _)) = name.split_once('.') else {
        return false;
    };
    ctx.modules.contains_key(base) && !ctx.pool_mods.contains(base)
}

fn collect_acquired_pools(stmts: &[StmtIr], out: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            StmtIr::Acquire { pool, .. } => {
                out.insert(pool.clone());
            }
            StmtIr::ScopedAcquire { pool, body, .. } => {
                out.insert(pool.clone());
                collect_acquired_pools(body, out);
            }
            StmtIr::Block { body, .. } | StmtIr::Loop { body } => {
                collect_acquired_pools(body, out);
            }
            StmtIr::Branch { arms, .. } => {
                for arm in arms {
                    collect_acquired_pools(arm, out);
                }
            }
            StmtIr::Try {
                body,
                handlers,
                else_body,
                finally_body,
            } => {
                collect_acquired_pools(body, out);
                for handler in handlers {
                    collect_acquired_pools(handler, out);
                }
                collect_acquired_pools(else_body, out);
                collect_acquired_pools(finally_body, out);
            }
            _ => {}
        }
    }
}
