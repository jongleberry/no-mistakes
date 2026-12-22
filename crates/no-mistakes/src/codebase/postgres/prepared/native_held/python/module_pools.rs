//! Module-level Python pool and non-pool seeding for held-client analysis.
use super::super::model::{BindingKind, FuncIr, StmtIr};
use super::exprs::{ident_name, unwrap_await};
use super::nested::{is_non_pool_ctor_expr, is_pool_ctor_expr};
use super::{stmts, PyCtx};
use ruff_python_ast::{Expr, Stmt};
use std::collections::BTreeSet;

#[derive(Default)]
struct ModulePools {
    init: Vec<StmtIr>,
    known: BTreeSet<String>,
}

impl ModulePools {
    fn record_binding(
        &mut self,
        target: String,
        value: Option<&Expr>,
        ann_kind: BindingKind,
        ctx: &PyCtx,
    ) {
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
        }
        match ann_kind {
            BindingKind::Pool => {
                self.init.push(StmtIr::OpaquePool {
                    binding: target.clone(),
                });
                self.known.insert(target);
            }
            BindingKind::NonPool => {
                self.init.push(StmtIr::NonPool {
                    binding: target.clone(),
                });
                self.known.insert(target);
            }
            BindingKind::Unknown => {
                if value.is_some_and(|v| is_non_pool_ctor_expr(v, ctx)) {
                    self.init.push(StmtIr::NonPool {
                        binding: target.clone(),
                    });
                    self.known.insert(target);
                } else if self.known.remove(&target) {
                    self.init.push(StmtIr::Clobber { binding: target });
                }
            }
        }
    }
}

pub(super) fn collect_module_init(suite: &[Stmt], ctx: &PyCtx) -> Vec<StmtIr> {
    let mut pools = ModulePools::default();
    for stmt in suite {
        match stmt {
            Stmt::Assign(a) => {
                if let Some(target) = a.targets.first().and_then(ident_name) {
                    pools.record_binding(target, Some(&a.value), BindingKind::Unknown, ctx);
                }
            }
            Stmt::AnnAssign(a) => {
                if let Some(target) = ident_name(&a.target) {
                    let ann_kind = ctx.classify_annotation(&a.annotation);
                    pools.record_binding(target, a.value.as_deref(), ann_kind, ctx);
                }
            }
            _ => {}
        }
    }
    pools.init
}

pub(super) fn collect_module_body(suite: &[Stmt], ctx: &PyCtx, funcs: &mut Vec<FuncIr>) {
    let mut body = Vec::new();
    for stmt in suite {
        if !matches!(
            stmt,
            Stmt::Import(_)
                | Stmt::ImportFrom(_)
                | Stmt::FunctionDef(_)
                | Stmt::ClassDef(_)
                | Stmt::TypeAlias(_)
                | Stmt::Pass(_)
        ) {
            stmts::extract_stmts(std::slice::from_ref(stmt), ctx, &mut body);
        }
    }
    if !body.is_empty() {
        funcs.push(FuncIr {
            name: "<module>".to_owned(),
            pool_params: Vec::new(),
            shadowed_params: Vec::new(),
            body,
        });
    }
}

pub(super) fn collect_class_body(
    name: &str,
    stmts_in: &[Stmt],
    ctx: &PyCtx,
    out: &mut Vec<FuncIr>,
) {
    let mut body = Vec::new();
    for stmt in stmts_in {
        let is_exec = match stmt {
            Stmt::FunctionDef(_)
            | Stmt::ClassDef(_)
            | Stmt::Import(_)
            | Stmt::ImportFrom(_)
            | Stmt::TypeAlias(_)
            | Stmt::Pass(_) => false,
            Stmt::AnnAssign(a) => a.value.is_some(),
            _ => true,
        };
        if is_exec {
            stmts::extract_stmts(std::slice::from_ref(stmt), ctx, &mut body);
        }
    }
    if !body.is_empty() {
        out.push(FuncIr {
            name: format!("<class:{name}>"),
            pool_params: Vec::new(),
            shadowed_params: Vec::new(),
            body,
        });
    }
}
