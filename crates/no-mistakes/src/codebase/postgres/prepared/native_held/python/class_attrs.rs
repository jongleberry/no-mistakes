//! Python class-attribute and function collection helpers.
use super::super::model::{FuncIr, StmtIr};
use super::exprs::{ident_name, recv_name};
use super::nested::{is_non_pool_ctor_expr, is_pool_ctor_expr};
use super::{stmts, PyCtx};
use ruff_python_ast::Stmt;

pub(super) fn collect_funcs(
    stmts_in: &[Stmt],
    class_attrs: &[(String, bool)],
    ctx: &PyCtx,
    out: &mut Vec<FuncIr>,
) {
    for stmt in stmts_in {
        match stmt {
            Stmt::FunctionDef(f) => {
                let mut pool_params = Vec::new();
                let mut shadowed_params = Vec::new();
                let mut body = Vec::new();
                seed_class_attrs(class_attrs, &mut body);
                for (idx, param) in f
                    .parameters
                    .posonlyargs
                    .iter()
                    .chain(f.parameters.args.iter())
                    .enumerate()
                {
                    let name = param.parameter.name.to_string();
                    let ann = param.parameter.annotation.as_deref();
                    if ann.is_some_and(|a| ctx.is_pool_annotation(a)) {
                        pool_params.push((name, Some(idx)));
                    } else {
                        shadowed_params.push(name.clone());
                        if ann.is_some() {
                            body.push(StmtIr::NonPool { binding: name });
                        }
                    }
                }
                for param in &f.parameters.kwonlyargs {
                    let name = param.parameter.name.to_string();
                    let ann = param.parameter.annotation.as_deref();
                    if ann.is_some_and(|a| ctx.is_pool_annotation(a)) {
                        pool_params.push((name, None));
                    } else {
                        shadowed_params.push(name.clone());
                        if ann.is_some() {
                            body.push(StmtIr::NonPool { binding: name });
                        }
                    }
                }
                stmts::extract_stmts(&f.body, ctx, &mut body);
                out.push(FuncIr {
                    name: f.name.to_string(),
                    pool_params,
                    shadowed_params,
                    body,
                });
            }
            Stmt::ClassDef(c) => {
                let attrs = collect_class_attrs(&c.body, ctx);
                collect_funcs(&c.body, &attrs, ctx, out);
            }
            _ => {}
        }
    }
}

fn seed_class_attrs(class_attrs: &[(String, bool)], body: &mut Vec<StmtIr>) {
    for (attr, is_pool) in class_attrs {
        body.push(if *is_pool {
            StmtIr::OpaquePool {
                binding: attr.clone(),
            }
        } else {
            StmtIr::NonPool {
                binding: attr.clone(),
            }
        });
    }
}

fn collect_class_attrs(stmts_in: &[Stmt], ctx: &PyCtx) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for stmt in stmts_in {
        match stmt {
            Stmt::AnnAssign(a) => {
                if let Some(name) = ident_name(&a.target) {
                    out.push((
                        format!("self.{name}"),
                        ctx.is_pool_annotation(&a.annotation),
                    ));
                }
            }
            Stmt::FunctionDef(f) if f.name.as_str() == "__init__" => {
                collect_init_attrs(&f.body, ctx, &mut out);
            }
            _ => {}
        }
    }
    out
}

fn collect_init_attrs(body: &[Stmt], ctx: &PyCtx, out: &mut Vec<(String, bool)>) {
    for stmt in body {
        match stmt {
            Stmt::AnnAssign(a) => {
                if let Some(name) = recv_name(&a.target, ctx).filter(|n| n.starts_with("self.")) {
                    out.push((name, ctx.is_pool_annotation(&a.annotation)));
                }
            }
            Stmt::Assign(a) => {
                if let Some(name) = a
                    .targets
                    .first()
                    .and_then(|t| recv_name(t, ctx))
                    .filter(|n| n.starts_with("self."))
                {
                    if is_pool_ctor_expr(&a.value, ctx) {
                        out.push((name, true));
                    } else if is_non_pool_ctor_expr(&a.value, ctx) {
                        out.push((name, false));
                    }
                }
            }
            _ => {}
        }
    }
}
