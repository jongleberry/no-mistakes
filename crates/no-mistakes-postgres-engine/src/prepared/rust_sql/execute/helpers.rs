use super::origin::{self, built};
use crate::prepared::rust_sql::{bindings::Bindings, function_name, macros, resolve};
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
        step_prefix_stmt(
            statement,
            (bindings, &[], &params),
            &mut invalidated,
            &mut local_queries,
        );
    }
    let (start, binds, chain_ordering_only) =
        resolve_chain(expr, (bindings, &[], &params), &invalidated, &local_queries)?;
    let (text, callee) = returned_text(signature, prefix, expr, bindings);
    Some(Returned {
        start,
        binds,
        escaped: !private || early_return,
        ordering_only: chain_ordering_only || !matches!(tail, Stmt::Expr(_, None)),
        text,
        callee,
    })
}

// The text analysis runs over the same prelude with each parameter as an input
// handle, so a parameter reaching the helper's SQL text keeps its origin.
fn returned_text(
    signature: &Signature,
    prefix: &[Stmt],
    expr: &Expr,
    bindings: &Bindings,
) -> (Option<super::text::Text>, Option<String>) {
    let mut scopes = vec![typed_parameters(signature)
        .into_iter()
        .map(|(index, name, ty)| {
            (
                name.clone(),
                super::scope::Handle::Input {
                    id: index as u32,
                    index,
                    name,
                    ty,
                },
            )
        })
        .collect()];
    for statement in prefix {
        super::helper_evaluate::evaluate(&mut scopes, statement, bindings, &[]);
    }
    let Some(built) = built(expr) else {
        return (None, None);
    };
    match &built.root {
        origin::Root::Sql {
            path, invocation, ..
        } if resolve(bindings, &[], path, true).is_some_and(|name| known_sql(&name)) => {
            let Some(name) = resolve(bindings, &[], path, true) else {
                return (None, None);
            };
            let text = macros::argument(&name, invocation)
                .and_then(|sql| sql)
                .map(|sql| super::text::expression(&scopes, &sql, bindings, &[]));
            (text, Some(name))
        }
        origin::Root::Call { path, args, .. }
            if resolve(bindings, &[], path, false).is_some_and(|name| known_sql(&name)) =>
        {
            let Some(name) = resolve(bindings, &[], path, false) else {
                return (None, None);
            };
            let text = args
                .first()
                .map(|expr| super::text::expression(&scopes, expr, bindings, &[]));
            (text, Some(name))
        }
        _ => (None, None),
    }
}

fn step_prefix_stmt(
    statement: &Stmt,
    ctx: (&Bindings, &[Bindings], &[String]),
    invalidated: &mut super::mutations::Names,
    local_queries: &mut BTreeMap<String, (u32, Vec<Bind>)>,
) {
    let binding = match statement {
        Stmt::Local(local) => pat_name(&local.pat).zip(
            local
                .init
                .as_ref()
                .filter(|init| init.diverge.is_none())
                .map(|i| &*i.expr),
        ),
        Stmt::Expr(Expr::Assign(assign), _) => {
            super::scope::moved_name(&assign.left).map(|n| (n, &*assign.right))
        }
        _ => None,
    };
    if let Some((name, rhs)) = binding {
        let mut expr_mutations = super::mutations::Names::default();
        expr_mutations.visit_expr(rhs);
        local_queries.retain(|key, _| !expr_mutations.contains(key));
        invalidated.visit_expr(rhs);
        match resolve_chain(rhs, ctx, invalidated, local_queries) {
            Some((start, binds, _)) => {
                local_queries.insert(name, (start, binds));
            }
            None => {
                local_queries.remove(&name);
            }
        }
        invalidated.preceding(statement);
        return;
    }
    let mut mutated = super::mutations::Names::default();
    mutated.preceding(statement);
    local_queries.retain(|key, _| !mutated.contains(key));
    invalidated.preceding(statement);
}

fn resolve_chain(
    expr: &Expr,
    (bindings, locals, params): (&Bindings, &[Bindings], &[String]),
    invalidated: &super::mutations::Names,
    local_queries: &BTreeMap<String, (u32, Vec<Bind>)>,
) -> Option<(u32, Vec<Bind>, bool)> {
    let built = built(expr)?;
    let (start, mut binds, local_root) = match &built.root {
        origin::Root::Sql { start, path, .. }
            if resolve(bindings, locals, path, true).is_some_and(|name| known_sql(&name)) =>
        {
            (*start, Vec::new(), false)
        }
        origin::Root::Call { start, path, .. }
            if resolve(bindings, locals, path, false).is_some_and(|name| known_sql(&name)) =>
        {
            (*start, Vec::new(), false)
        }
        origin::Root::Local(name) => {
            let (start, binds) = local_queries.get(&name.unraw().to_string())?.clone();
            (start, binds, true)
        }
        _ => return None,
    };
    binds.extend(built.binds.into_iter().map(|bind| {
        match bind.and_then(super::scope::moved_name) {
            Some(name) if !invalidated.contains(&name) => params
                .iter()
                .position(|parameter| parameter == &name)
                .map_or(Bind::Fixed(None), Bind::Param),
            _ => Bind::Fixed(None),
        }
    }));
    Some((start, binds, built.cloned || local_root))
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

fn typed_parameters(signature: &Signature) -> Vec<(usize, String, super::input_type::InputType)> {
    let mut position = 0usize;
    signature
        .inputs
        .iter()
        .filter_map(|input| match input {
            FnArg::Typed(pat) => {
                let index = position;
                position += 1;
                pat_name(&pat.pat).map(|name| (index, name, super::input_type::input_type(&pat.ty)))
            }
            FnArg::Receiver(_) => None,
        })
        .collect()
}

fn pat_name(pattern: &Pat) -> Option<String> {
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
