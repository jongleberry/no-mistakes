use crate::control_flow_shared::has_any;

pub(super) fn post_filter(text: &str) -> bool {
    has_any(
        text,
        &[
            ".items().iter().filter(",
            ".items.into_iter().filter(",
            ".items().into_iter().filter(",
            "items.iter().filter(",
            "items.into_iter().filter(",
        ],
    )
}

use super::flow::name;
use crate::flow_index::FlowIndex;
use syn::Expr;

pub(super) fn method(flow: &mut FlowIndex, expr: &Expr, m: &syn::ExprMethodCall) {
    if let Some(id) = name(&m.receiver) {
        flow.observe(&id, &m.method.to_string());
        if matches!(
            m.method.to_string().as_str(),
            "clone_from"
                | "clear"
                | "extend"
                | "retain"
                | "insert"
                | "remove"
                | "push"
                | "drain"
                | "append"
        ) {
            flow.write(&id);
        }
    }
    if m.method == "take" {
        if let Expr::MethodCall(send) = &*m.receiver {
            if send.method == "send" {
                flow.calls
                    .entry(send.method.span().byte_range().start)
                    .or_default()
                    .take = true;
            }
        }
    }
    if m.method == "send" {
        let key = m.method.span().byte_range().start;
        let (_, chain) = super::builder::unwind_method_chain(expr);
        for (method, args, _) in chain {
            if method == "set_request_items" {
                let input = args
                    .first()
                    .and_then(|arg| name(arg))
                    .map(|id| flow.request(&id));
                flow.calls.entry(key).or_default().requests = vec![input];
            } else if method == "request_items" {
                let input = args
                    .get(1)
                    .and_then(|arg| name(arg))
                    .map(|id| flow.request(&id));
                flow.calls.entry(key).or_default().requests.push(input);
            }
        }
    }
}

pub(super) fn field(flow: &FlowIndex, expr: &Expr) -> Option<crate::flow_index::Binding> {
    match expr {
        Expr::MethodCall(m) if m.method == "cloned" || m.method == "clone" => {
            field(flow, &m.receiver)
        }
        Expr::MethodCall(m) => flow.field(&name(&m.receiver)?, &m.method.to_string()),
        Expr::Field(f) => {
            let syn::Member::Named(id) = &f.member else {
                return None;
            };
            flow.field(&name(&f.base)?, &id.to_string())
        }
        Expr::Path(_) => flow.binding(&name(expr)?),
        _ => None,
    }
}

pub(super) fn pattern(flow: &mut FlowIndex, pat: &syn::Pat) {
    use syn::spanned::Spanned;
    let mut names = Vec::new();
    super::bindings::collect_pat_idents(pat, &mut names);
    for id in names {
        flow.declare(&id, pat.span().byte_range().start);
        flow.bind_value(id, None);
    }
}

pub(super) fn bind_match(flow: &mut FlowIndex, pat: &syn::Pat, expr: &Expr) {
    use crate::flow_index::Binding;
    let source = super::flow::send(expr)
        .map(Binding::Call)
        .or_else(|| field(flow, expr));
    pattern(flow, pat);
    if let syn::Pat::TupleStruct(tuple) = pat {
        if tuple.path.segments.last().is_some_and(|s| s.ident == "Ok") {
            if let Some(syn::Pat::Ident(id)) = tuple.elems.first() {
                flow.bind_value(id.ident.to_string(), source);
            }
        }
    }
}

pub(super) fn statements(flow: &mut FlowIndex, block: &syn::Block) {
    use syn::{visit::Visit, Stmt};
    let terminal = flow.terminal;
    let mut suffix = block.stmts.len();
    if matches!(
        block.stmts.last(),
        Some(Stmt::Expr(Expr::Return(_) | Expr::Break(_), _))
    ) {
        suffix -= 1;
        while suffix > 0
            && matches!(
                block.stmts[suffix - 1],
                Stmt::Expr(Expr::Assign(_) | Expr::MethodCall(_) | Expr::Call(_), _)
            )
        {
            suffix -= 1;
        }
    }
    for (index, statement) in block.stmts.iter().enumerate() {
        if index == suffix {
            flow.terminal = flow.current;
        }
        flow.visit_stmt(statement);
    }
    flow.terminal = terminal;
}
