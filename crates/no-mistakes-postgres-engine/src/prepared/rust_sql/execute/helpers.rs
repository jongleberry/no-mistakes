use crate::prepared::rust_sql::{bindings::Bindings, function_name};
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::visit::Visit;
use syn::{Block, Expr, ExprClosure, ExprReturn, FnArg, Item, Pat, Signature, Stmt, Visibility};

#[derive(Clone)]
pub(super) struct Returned {
    pub start: u32,
    pub binds: Vec<Bind>,
    pub escaped: bool,
    pub ordering_only: bool,
    pub text: Option<super::text::Text>,
    /// The SQLx function the helper's own query root calls.
    pub callee: Option<String>,
}

#[derive(Clone)]
pub(super) enum Bind {
    Param(usize),
    Fixed(Option<String>),
}

pub(super) fn collect(items: &[Item]) -> BTreeMap<String, Returned> {
    let mut helpers = BTreeMap::new();
    let bindings = Bindings::collect(items);
    for item in items {
        if let Item::Fn(item) = item {
            let private = matches!(item.vis, Visibility::Inherited);
            if let Some(returned) = returned_query(&item.sig, &item.block, &bindings, private) {
                helpers.insert(item.sig.ident.unraw().to_string(), returned);
            }
        }
    }
    helpers
}

pub(super) fn tail_expr(block: &Block) -> Option<&Expr> {
    match block.stmts.last()? {
        Stmt::Expr(Expr::Return(ExprReturn { expr, .. }), _) => expr.as_deref(),
        Stmt::Expr(expr, None) => Some(expr),
        _ => None,
    }
}

fn returned_query(
    signature: &Signature,
    block: &Block,
    bindings: &Bindings,
    private: bool,
) -> Option<Returned> {
    let (tail, prefix) = block.stmts.split_last()?;
    let expr = tail_expr(block)?;
    let early_return = prefix.iter().any(has_early_return);
    let fn_locals = Bindings::function(signature, block);
    let params = parameters(signature);
    let mut invalidated = super::mutations::Names::default();
    let mut local_queries: BTreeMap<String, (u32, Vec<Bind>)> = BTreeMap::new();
    let prelude_drop = !bindings.shadows("drop") && !fn_locals.shadows("drop");
    for statement in prefix {
        if prelude_drop && super::deferred::drops_future(statement) {
            continue;
        }
        super::helper_chain::step_prefix_stmt(
            statement,
            (bindings, &[], &params),
            &mut invalidated,
            &mut local_queries,
        );
    }
    let (start, binds, chain_ordering_only) = super::helper_chain::resolve_chain(
        expr,
        (bindings, &[], &params),
        &invalidated,
        &local_queries,
    )?;
    let (text, callee) = super::helper_text::returned_text(signature, prefix, expr, bindings);
    Some(Returned {
        start,
        binds,
        escaped: !private || early_return,
        ordering_only: chain_ordering_only || !matches!(tail, Stmt::Expr(_, None)),
        text,
        callee,
    })
}

fn has_early_return(statement: &Stmt) -> bool {
    #[derive(Default)]
    struct Returns(bool);
    impl Visit<'_> for Returns {
        fn visit_expr_return(&mut self, _: &ExprReturn) {
            self.0 = true;
        }
        fn visit_item(&mut self, _: &Item) {}
        fn visit_expr_closure(&mut self, _: &ExprClosure) {}
        fn visit_expr_async(&mut self, _: &syn::ExprAsync) {}
    }
    let mut finder = Returns::default();
    finder.visit_stmt(statement);
    finder.0
}

pub(super) fn known_sql(name: &str) -> bool {
    function_name(name)
        || matches!(
            name,
            "query_unchecked" | "query_as_unchecked" | "query_scalar_unchecked"
        )
}

fn parameters(signature: &Signature) -> Vec<String> {
    signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(pat) => pat_name(&pat.pat),
            FnArg::Receiver(_) => None,
        })
        .collect()
}

pub(super) fn pat_name(pattern: &Pat) -> Option<String> {
    match pattern {
        Pat::Ident(name) => Some(name.ident.unraw().to_string()),
        Pat::Type(inner) => pat_name(&inner.pat),
        Pat::Paren(inner) => pat_name(&inner.pat),
        _ => None,
    }
}

pub(super) fn path_ident(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Path(path) => path.path.get_ident().map(|ident| ident.unraw().to_string()),
        Expr::Paren(inner) => path_ident(&inner.expr),
        _ => None,
    }
}
