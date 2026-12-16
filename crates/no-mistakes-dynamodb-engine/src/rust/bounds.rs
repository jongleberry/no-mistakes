use super::flow::name;
use crate::flow_index::FlowIndex;
use syn::spanned::Spanned;
use syn::{BinOp, Block, Expr, Stmt};

pub(super) fn nonempty(expr: &Expr) -> bool {
    fn integer(expr: &Expr) -> Option<u64> {
        let Expr::Lit(lit) = expr else { return None };
        let syn::Lit::Int(value) = &lit.lit else {
            return None;
        };
        value.base10_parse().ok()
    }
    match expr {
        Expr::Array(array) => !array.elems.is_empty(),
        Expr::Range(range) => {
            let (Some(start), Some(end)) = (
                range.start.as_deref().and_then(integer),
                range.end.as_deref().and_then(integer),
            ) else {
                return false;
            };
            start < end || start == end && matches!(range.limits, syn::RangeLimits::Closed(_))
        }
        _ => false,
    }
}

fn cap(expr: &Expr, exit: bool, advances: &impl Fn(&str) -> bool) -> bool {
    let Expr::Binary(b) = expr else { return false };
    if matches!(b.op, BinOp::And(_)) && !exit || matches!(b.op, BinOp::Or(_)) && exit {
        return cap(&b.left, exit, advances) || cap(&b.right, exit, advances);
    }
    let direction = if exit {
        matches!(b.op, BinOp::Ge(_) | BinOp::Gt(_))
    } else {
        matches!(b.op, BinOp::Lt(_) | BinOp::Le(_))
    };
    direction
        && name(&b.left).is_some_and(|id| advances(&id))
        && matches!(
            name(&b.left).as_deref(),
            Some("pages" | "page_count" | "attempt" | "attempts" | "retries")
        )
        && matches!(&*b.right, Expr::Lit(_) | Expr::Path(_))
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
    let bounded = test.is_some_and(|e| cap(e, false, &advances))
        || body.stmts.iter().any(|s| {
            matches!(s, Stmt::Expr(Expr::If(i), _)
            if i.then_branch.span().byte_range().end <= end && cap(&i.cond,true,&advances) && exits(flow, &i.then_branch))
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

// A labeled break only stops iteration when it names an enclosing loop.
// In particular, breaking out of the final labeled block still falls through.
fn exits_loop(flow: &FlowIndex, expr: &Expr) -> bool {
    match expr {
        Expr::Break(b) => b.label.as_ref().is_none_or(|label| {
            flow.labels
                .iter()
                .any(|(name, _)| label.ident == name.as_str())
        }),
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
