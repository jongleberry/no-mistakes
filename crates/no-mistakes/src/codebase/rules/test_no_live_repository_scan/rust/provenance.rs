use super::eval::{eval_call, eval_macro, eval_method_call};
use std::collections::HashMap;
use syn::{Expr, Item, Pat, Stmt};

pub(super) const UNRESOLVED: &str = "unresolved root";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PathKind {
    // Zero means outside a fixture. Count from the outermost fixture segment.
    Root(&'static str, usize),
    Unresolved,
    Other,
}

impl PathKind {
    pub(super) fn is_live(self) -> Option<&'static str> {
        match self {
            Self::Root(origin, 0) => Some(origin),
            Self::Unresolved => Some(UNRESOLVED),
            Self::Root(..) | Self::Other => None,
        }
    }
}

pub(super) struct FileEnv<'a> {
    pub(super) fixture_dirs: &'a [&'a str],
    pub(super) fn_returns: HashMap<String, PathKind>,
}

pub(super) fn collect_item_fns<'a>(items: &'a [Item], out: &mut Vec<&'a syn::ItemFn>) {
    for item in items {
        match item {
            Item::Fn(item_fn) => out.push(item_fn),
            Item::Mod(item_mod) => {
                if let Some((_, nested)) = &item_mod.content {
                    collect_item_fns(nested, out);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn eval_block(
    block: &syn::Block,
    file_env: &FileEnv<'_>,
    locals: &mut HashMap<String, PathKind>,
) -> PathKind {
    let mut result = PathKind::Other;
    for stmt in &block.stmts {
        result = match stmt {
            Stmt::Local(local) => {
                let kind = local.init.as_ref().map_or(PathKind::Other, |init| {
                    eval_expr(&init.expr, file_env, locals)
                });
                bind_pat(&local.pat, kind, locals);
                PathKind::Other
            }
            Stmt::Expr(expr, semi) => {
                let val = eval_stmt_expr(expr, file_env, locals);
                if semi.is_none() {
                    val
                } else {
                    PathKind::Other
                }
            }
            Stmt::Item(_) | Stmt::Macro(_) => PathKind::Other,
        };
    }
    result
}

fn eval_stmt_expr(
    expr: &Expr,
    file_env: &FileEnv<'_>,
    locals: &mut HashMap<String, PathKind>,
) -> PathKind {
    match expr {
        Expr::Assign(assign) => {
            let kind = eval_expr(&assign.right, file_env, locals);
            if let Some(ident) = root_ident(&assign.left) {
                locals.insert(ident, kind);
            }
            PathKind::Other
        }
        Expr::MethodCall(call) if call.method == "push" && call.args.len() == 1 => {
            if let Some(ident) = root_ident(&call.receiver) {
                let current = locals.get(&ident).copied().unwrap_or(PathKind::Other);
                let arg = eval_expr(&call.args[0], file_env, locals);
                locals.insert(
                    ident,
                    super::eval::apply_join(current, &call.args[0], arg, file_env.fixture_dirs),
                );
                return PathKind::Other;
            }
            eval_expr(expr, file_env, locals)
        }
        _ => eval_expr(expr, file_env, locals),
    }
}

pub(super) fn bind_pat(pat: &Pat, kind: PathKind, locals: &mut HashMap<String, PathKind>) {
    match pat {
        Pat::Ident(pat_ident) => {
            locals.insert(pat_ident.ident.to_string(), kind);
        }
        Pat::Type(pat_type) => bind_pat(&pat_type.pat, kind, locals),
        _ => {}
    }
}

pub(super) fn root_ident(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(p) => p.path.get_ident().map(ToString::to_string),
        Expr::Reference(r) => root_ident(&r.expr),
        _ => None,
    }
}

pub(super) fn eval_expr(
    expr: &Expr,
    file_env: &FileEnv<'_>,
    locals: &HashMap<String, PathKind>,
) -> PathKind {
    match expr {
        Expr::Macro(mac) => eval_macro(&mac.mac, file_env, locals),
        Expr::Path(p) => p
            .path
            .get_ident()
            .and_then(|ident| locals.get(&ident.to_string()).copied())
            .unwrap_or(PathKind::Other),
        Expr::Reference(r) => eval_expr(&r.expr, file_env, locals),
        Expr::Paren(p) => eval_expr(&p.expr, file_env, locals),
        Expr::Group(g) => eval_expr(&g.expr, file_env, locals),
        Expr::Try(t) => eval_expr(&t.expr, file_env, locals),
        Expr::Cast(c) => eval_expr(&c.expr, file_env, locals),
        Expr::Block(b) => eval_block(&b.block, file_env, &mut locals.clone()),
        Expr::Call(call) => eval_call(call, file_env, locals),
        Expr::MethodCall(call) => eval_method_call(call, file_env, locals),
        Expr::Return(ret) => ret
            .expr
            .as_deref()
            .map_or(PathKind::Other, |inner| eval_expr(inner, file_env, locals)),
        _ => PathKind::Other,
    }
}
