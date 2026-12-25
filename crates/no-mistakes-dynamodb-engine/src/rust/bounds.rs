use super::flow::name;
use crate::flow_index::{FlowIndex, Loop};
use syn::spanned::Spanned;
use syn::{BinOp, Block, Expr, Stmt};

fn cap(expr: &Expr, exit: bool, scope: &Loop, advances: &impl Fn(&str) -> bool) -> bool {
    let Expr::Binary(b) = expr else { return false };
    if matches!(b.op, BinOp::And(_)) && !exit || matches!(b.op, BinOp::Or(_)) && exit {
        return cap(&b.left, exit, scope, advances) || cap(&b.right, exit, scope, advances);
    }
    let direction = if exit {
        matches!(b.op, BinOp::Ge(_) | BinOp::Gt(_))
    } else {
        matches!(b.op, BinOp::Lt(_) | BinOp::Le(_))
    };
    direction
        && name(&b.left).is_some_and(|id| advances(&id))
        && match &*b.right {
            Expr::Lit(_) => true,
            // A path such as `Self::MAX` has no single name and is a constant.
            limit @ Expr::Path(_) => name(limit).is_none_or(|id| scope.keeps(&id)),
            _ => false,
        }
}

fn increment(expr: &Expr, id: &str) -> bool {
    matches!(expr, Expr::Binary(b) if matches!(b.op, BinOp::AddAssign(_))
        && name(&b.left).as_deref() == Some(id)
        && matches!(&*b.right, Expr::Lit(n) if matches!(&n.lit, syn::Lit::Int(i) if i.base10_parse::<u64>().is_ok_and(|v| v>0))))
}

pub(super) fn delay(expr: &Expr) -> bool {
    let (expr, awaited) = match expr {
        Expr::Await(a) => (&*a.base, true),
        _ => (expr, false),
    };
    let Expr::Call(c) = expr else { return false };
    let Expr::Path(path) = &*c.func else {
        return false;
    };
    let mut parts = path.path.segments.iter().map(|s| &s.ident);
    matches!((parts.next(), parts.next(), parts.next(), parts.next()), (Some(root),Some(module),Some(method),None)
        if method == "sleep" && ((awaited && root == "tokio" && module == "time") || (root == "std" && module == "thread")))
}

pub(super) fn finish(flow: &mut FlowIndex, body: &Block, test: Option<&Expr>) {
    let Some(scope) = flow.current.and_then(|key| flow.loops.get(&key)) else {
        return;
    };
    let end = scope.first_continue.unwrap_or(usize::MAX);
    let prefix = body
        .stmts
        .iter()
        .take_while(|s| s.span().byte_range().end <= end);
    let advances = |id: &str| {
        scope.single_write(id)
            && prefix
                .clone()
                .any(|s| matches!(s, Stmt::Expr(e, _) if increment(e,id)))
    };
    let bounded = test.is_some_and(|e| cap(e, false, scope, &advances))
        || body.stmts.iter().any(|s| {
            matches!(s, Stmt::Expr(Expr::If(i), _)
            if i.then_branch.span().byte_range().end <= end && cap(&i.cond, true, scope, &advances) && exits(flow, &i.then_branch))
        });
    let terminal = terminal_block(flow, body);
    if let Some(scope) = flow.active() {
        scope.terminal = terminal;
        scope.bounded |= bounded;
        scope.backoff = prefix
            .clone()
            .any(|s| matches!(s, Stmt::Expr(e, _) if delay(e)));
    }
}

/// The loop that a break leaves: the one its label names, or the innermost.
/// Breaking out of a labeled block leaves none and still falls through.
pub(super) fn left_loop(flow: &FlowIndex, node: &syn::ExprBreak) -> Option<usize> {
    let Some(label) = &node.label else {
        return flow.current;
    };
    let mut labels = flow.labels.iter().rev();
    let (name, key) = labels.find(|(name, _)| label.ident == name.as_str())?;
    let at = node.span().byte_range().start;
    let leaves_block = flow
        .block_labels
        .iter()
        .any(|(id, span)| id == name && span.start > *key && span.contains(&at));
    (!leaves_block).then_some(*key)
}

fn exits_loop(flow: &FlowIndex, expr: &Expr) -> bool {
    match expr {
        Expr::Break(b) => left_loop(flow, b).is_some(),
        Expr::Return(_) => true,
        _ => false,
    }
}

pub(super) fn exits(flow: &FlowIndex, block: &Block) -> bool {
    matches!(block.stmts.last(), Some(Stmt::Expr(expr, _)) if exits_loop(flow, expr))
}

fn terminal_block(flow: &FlowIndex, block: &Block) -> bool {
    matches!(block.stmts.last(), Some(Stmt::Expr(expr, _)) if terminal(flow, expr))
}

fn terminal(flow: &FlowIndex, expr: &Expr) -> bool {
    match expr {
        Expr::Continue(_) => true,
        Expr::Block(b) => terminal_block(flow, &b.block),
        Expr::If(i) => {
            terminal_block(flow, &i.then_branch)
                && i.else_branch
                    .as_ref()
                    .is_some_and(|(_, other)| terminal(flow, other))
        }
        _ => exits_loop(flow, expr),
    }
}
