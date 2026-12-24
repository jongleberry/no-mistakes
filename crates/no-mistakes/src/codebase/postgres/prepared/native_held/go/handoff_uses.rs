//! What one mention of a connection in a Go helper does with it.
use super::super::model::Effect;
use super::handoffs::Known;
use super::paths::named_children;
use super::scopes::declares;
use super::GoCtx;
use tree_sitter::Node;

/// What one mention of the connection does with it.
pub(super) enum Use<'a> {
    Keeps,
    /// The connection is given back once this call has run.
    Releases(Node<'a>),
    Unread,
}

pub(super) fn use_of<'a>(node: Node<'a>, ctx: &GoCtx<'a>, known: &Known<'a>) -> Use<'a> {
    let Some(parent) = node.parent() else {
        return Use::Unread;
    };
    let call_of = |function: Node<'a>| {
        let call = function.parent()?;
        (call.child_by_field_name("function") == Some(function)).then_some(call)
    };
    match parent.kind() {
        // A method of the connection, or a field of it.
        "selector_expression" if parent.child_by_field_name("operand") == Some(node) => {
            let field = parent.child_by_field_name("field");
            match field.map_or("", |field| ctx.text(field)) {
                "Release" | "Close" | "Commit" | "Rollback" => {
                    call_of(parent).map_or(Use::Unread, Use::Releases)
                }
                "Hijack" => Use::Unread,
                _ => Use::Keeps,
            }
        }
        "argument_list" => passed_on(node, parent, ctx, known),
        "binary_expression" => Use::Keeps,
        _ => Use::Unread,
    }
}

/// What happens to a connection that one helper passes to another.
fn passed_on<'a>(node: Node<'a>, args: Node<'a>, ctx: &GoCtx<'a>, known: &Known<'a>) -> Use<'a> {
    let Some(call) = args.parent() else {
        return Use::Unread;
    };
    let callee = call.child_by_field_name("function");
    let callee = callee.filter(|callee| callee.kind() == "identifier");
    // A variable of this name hides the function of the package.
    let helper = callee.and_then(|callee| {
        let name = ctx.text(callee);
        let helper = known.get(name)?;
        (!declares(call, name, ctx)).then_some(helper)
    });
    let index = named_children(args).iter().position(|arg| *arg == node);
    let inner = helper
        .zip(index)
        .and_then(|(helper, index)| helper.params.get(index))
        .map(|param| param.effect);
    match inner {
        Some(Effect::Keeps) => Use::Keeps,
        Some(Effect::ReleasesDuring | Effect::ReleasesAtReturn) => Use::Releases(call),
        _ => Use::Unread,
    }
}
