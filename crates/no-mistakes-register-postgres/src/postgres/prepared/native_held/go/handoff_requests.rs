//! Whether a helper makes its requests while it still holds the connection that it received.
use super::super::model::Requests;
use super::handoff_order::{can_precede, is_deferred_past, runs_before};
use super::handoff_timing::is_uncalled;
use super::handoffs::Known;
use super::package_io::requests_here;
use super::paths::{call_args, named_children};
use super::scopes::declares;
use super::GoCtx;
use tree_sitter::Node;

/// A use of the connection that gives it back, or that is not followed.
pub(super) struct GiveUp<'a> {
    pub(super) node: Node<'a>,
    /// The connection is certain to be given back once `node` has run.
    pub(super) releases: bool,
}

/// What the requests in `body` find, for the parameter called `name`.
pub(super) fn requests<'a>(
    body: Node<'a>,
    name: &str,
    give_ups: &[GiveUp<'a>],
    ctx: &GoCtx<'a>,
    known: &Known<'a>,
) -> Requests {
    let mut found = Requests::None;
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        // A function literal that is not called here makes no request of this helper.
        if is_uncalled(node) {
            continue;
        }
        stack.extend(named_children(node));
        if node.kind() != "call_expression" {
            continue;
        }
        let Some(inside) = request_at(node, name, ctx, known) else {
            continue;
        };
        found = either(found, seen_at(node, inside, body, give_ups));
        if found == Requests::Held {
            break;
        }
    }
    found
}

/// The request that `call` makes, itself or through a function of the package.
fn request_at<'a>(
    call: Node<'a>,
    name: &str,
    ctx: &GoCtx<'a>,
    known: &Known<'a>,
) -> Option<Requests> {
    if requests_here(call, ctx) {
        return Some(Requests::Held);
    }
    let callee = call.child_by_field_name("function")?;
    if callee.kind() != "identifier" {
        return None;
    }
    let helper = known.get(ctx.text(callee)).filter(|helper| helper.asks)?;
    // Only now, because it walks the whole function.
    if declares(call, ctx.text(callee), ctx) {
        return None;
    }
    let args = call.child_by_field_name("arguments").map(call_args);
    let index = args.and_then(|args| args.iter().position(|arg| ctx.text(*arg) == name));
    let Some(index) = index else {
        return Some(Requests::Held);
    };
    let param = helper.params.get(index);
    Some(param.map_or(Requests::Unsure, |param| param.requests))
}

/// What the request at `call` finds, when the helper that makes it finds `inside`.
fn seen_at(call: Node<'_>, inside: Requests, body: Node<'_>, give_ups: &[GiveUp<'_>]) -> Requests {
    if inside == Requests::Released {
        return inside;
    }
    // Anything under a `defer` may follow any release of the same function, and no release is
    // proven to come before it.
    let mut earlier = give_ups
        .iter()
        .filter(|give_up| give_up.node != call)
        .filter(|give_up| {
            is_deferred_past(call, give_up.node, body) || can_precede(give_up.node, call, body)
        })
        .peekable();
    if earlier.peek().is_none() {
        return inside;
    }
    let released = earlier.any(|give_up| {
        !is_deferred_past(call, give_up.node, body)
            && give_up.releases
            && runs_before(give_up.node, call)
    });
    if released {
        Requests::Released
    } else {
        Requests::Unsure
    }
}

/// One request that is certain to find the connection held decides for the whole helper.
fn either(a: Requests, b: Requests) -> Requests {
    match (a, b) {
        (Requests::None, other) | (other, Requests::None) => other,
        (Requests::Held, _) | (_, Requests::Held) => Requests::Held,
        (Requests::Released, Requests::Released) => Requests::Released,
        _ => Requests::Unsure,
    }
}
