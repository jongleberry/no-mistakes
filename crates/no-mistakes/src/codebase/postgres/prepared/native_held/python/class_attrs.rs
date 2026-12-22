//! Python class-attribute and function collection helpers.
use super::super::model::{BindingKind, FuncIr, StmtIr};
use super::exprs::{ident_name, recv_name, unwrap_await};
use super::module_pools::collect_class_body;
use super::nested::{is_non_pool_ctor_expr, is_pool_ctor_expr};
use super::{stmts, PyCtx};
use ruff_python_ast::{Expr, Parameters, Stmt};
use std::collections::BTreeMap;

pub(super) fn collect_funcs(
    stmts_in: &[Stmt],
    class_attrs: &[(String, BindingKind)],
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
                seed_params(
                    &f.parameters,
                    ctx,
                    &mut pool_params,
                    &mut shadowed_params,
                    &mut body,
                );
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
                collect_class_body(&c.name, &c.body, ctx, out);
                collect_funcs(&c.body, &attrs, ctx, out);
            }
            _ => {}
        }
    }
}

fn seed_params(
    params: &Parameters,
    ctx: &PyCtx,
    pool_params: &mut Vec<(String, Option<usize>)>,
    shadowed_params: &mut Vec<String>,
    body: &mut Vec<StmtIr>,
) {
    let pos = params
        .posonlyargs
        .iter()
        .chain(params.args.iter())
        .enumerate()
        .map(|(i, p)| (Some(i), p));
    let kw = params.kwonlyargs.iter().map(|p| (None, p));
    for (idx, param) in pos.chain(kw) {
        let name = param.parameter.name.to_string();
        let kind = param
            .parameter
            .annotation
            .as_deref()
            .map_or(BindingKind::Unknown, |a| ctx.classify_annotation(a));
        match kind {
            BindingKind::Pool => pool_params.push((name, idx)),
            BindingKind::NonPool => {
                shadowed_params.push(name.clone());
                body.push(StmtIr::NonPool { binding: name });
            }
            BindingKind::Unknown => shadowed_params.push(name),
        }
    }
}

fn seed_class_attrs(class_attrs: &[(String, BindingKind)], body: &mut Vec<StmtIr>) {
    for (attr, kind) in class_attrs {
        match kind {
            BindingKind::Pool => body.push(StmtIr::OpaquePool {
                binding: attr.clone(),
            }),
            BindingKind::NonPool => body.push(StmtIr::NonPool {
                binding: attr.clone(),
            }),
            BindingKind::Unknown => {}
        }
    }
}

fn collect_class_attrs(stmts_in: &[Stmt], ctx: &PyCtx) -> Vec<(String, BindingKind)> {
    let mut attrs: BTreeMap<String, BindingKind> = BTreeMap::new();
    for stmt in stmts_in {
        match stmt {
            Stmt::AnnAssign(a) => {
                if let Some(name) = ident_name(&a.target) {
                    let kind = ctx.classify_annotation(&a.annotation);
                    merge_attr(&mut attrs, format!("self.{name}"), kind);
                }
            }
            Stmt::FunctionDef(f) => {
                let param_kinds = collect_param_kinds(&f.parameters, ctx);
                collect_method_attrs(&f.body, &param_kinds, ctx, &mut attrs);
            }
            _ => {}
        }
    }
    attrs.into_iter().collect()
}

fn collect_param_kinds(params: &Parameters, ctx: &PyCtx) -> BTreeMap<String, BindingKind> {
    params
        .posonlyargs
        .iter()
        .chain(params.args.iter())
        .chain(params.kwonlyargs.iter())
        .filter_map(|p| {
            let kind = ctx.classify_annotation(p.parameter.annotation.as_deref()?);
            (kind != BindingKind::Unknown).then(|| (p.parameter.name.to_string(), kind))
        })
        .collect()
}

fn collect_method_attrs(
    body: &[Stmt],
    param_kinds: &BTreeMap<String, BindingKind>,
    ctx: &PyCtx,
    attrs: &mut BTreeMap<String, BindingKind>,
) {
    for stmt in body {
        match stmt {
            Stmt::AnnAssign(a) => {
                if let Some(name) = recv_name(&a.target, ctx).filter(|n| n.starts_with("self.")) {
                    let mut kind = ctx.classify_annotation(&a.annotation);
                    if kind == BindingKind::Unknown {
                        if let Some(val) = a.value.as_deref() {
                            kind = classify_attr_rhs(val, param_kinds, ctx);
                        }
                    }
                    merge_attr(attrs, name, kind);
                }
            }
            Stmt::Assign(a) => {
                if let Some(name) = a
                    .targets
                    .first()
                    .and_then(|t| recv_name(t, ctx))
                    .filter(|n| n.starts_with("self."))
                {
                    let kind = classify_attr_rhs(&a.value, param_kinds, ctx);
                    merge_attr(attrs, name, kind);
                }
            }
            Stmt::If(i) => {
                collect_method_attrs(&i.body, param_kinds, ctx, attrs);
                for clause in &i.elif_else_clauses {
                    collect_method_attrs(&clause.body, param_kinds, ctx, attrs);
                }
            }
            Stmt::Try(t) => {
                collect_method_attrs(&t.body, param_kinds, ctx, attrs);
                collect_method_attrs(&t.orelse, param_kinds, ctx, attrs);
                collect_method_attrs(&t.finalbody, param_kinds, ctx, attrs);
            }
            Stmt::With(w) => collect_method_attrs(&w.body, param_kinds, ctx, attrs),
            _ => {}
        }
    }
}

fn classify_attr_rhs(
    val: &Expr,
    param_kinds: &BTreeMap<String, BindingKind>,
    ctx: &PyCtx,
) -> BindingKind {
    if is_pool_ctor_expr(val, ctx) {
        return BindingKind::Pool;
    }
    if let Some(src) = ident_name(unwrap_await(val)) {
        if let Some(&kind) = param_kinds.get(&src) {
            return kind;
        }
    }
    if is_non_pool_ctor_expr(val, ctx) {
        return BindingKind::NonPool;
    }
    BindingKind::Unknown
}

fn merge_attr(attrs: &mut BTreeMap<String, BindingKind>, name: String, kind: BindingKind) {
    if kind == BindingKind::Pool {
        attrs.insert(name, BindingKind::Pool);
    } else if kind == BindingKind::NonPool {
        attrs.entry(name).or_insert(BindingKind::NonPool);
    }
}
