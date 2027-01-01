//! Go standard-library calls that do I/O and whose result is assigned.
use super::super::model::{CallIr, StmtIr};
use super::paths::named_children;
use super::returns::is_func;
use super::GoCtx;
use std::iter::successors;
use tree_sitter::Node;

/// Records a call such as `resp, err := http.Get(url)`.
pub(super) fn record_assigned(
    call: Node<'_>,
    (pkg, func): (&str, &str),
    ctx: &GoCtx<'_>,
    out: &mut Vec<StmtIr>,
) {
    let path = ctx.imports.get(pkg).map_or("", String::as_str);
    if !does_io(path, func) || is_variable(pkg, call, ctx) {
        return;
    }
    out.push(StmtIr::PackageIo(CallIr {
        line: call.start_position().row + 1,
        callee: format!("{pkg}.{func}"),
        local_name: None,
        external_modules: ctx.external_modules(pkg),
        arg_names: Vec::new(),
        kw_args: Vec::new(),
    }));
}

/// Whether `call` is one of these `net/http` requests or servers, assigned or not.
pub(in super::super) fn is_request(call: &CallIr) -> bool {
    let func = call.callee.rsplit('.').next().unwrap_or_default();
    call.external_modules.iter().any(|path| does_io(path, func))
}

/// Whether `call` is written as one of them, and not through a variable.
pub(super) fn requests_here(call: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let function = call.child_by_field_name("function");
    let Some(function) = function.filter(|function| function.kind() == "selector_expression")
    else {
        return false;
    };
    let part = |field| {
        let node = function.child_by_field_name(field);
        node.map_or("", |node| ctx.text(node))
    };
    let pkg = part("operand");
    let path = ctx.imports.get(pkg).map_or("", String::as_str);
    does_io(path, part("field")) && !is_variable(pkg, call, ctx)
}

/// The other functions that return something only build a value, such as `http.NewRequest`, or
/// read from a reader that may be in memory, such as `http.ReadResponse`.
fn does_io(path: &str, func: &str) -> bool {
    path == "net/http"
        && matches!(
            func,
            "Get"
                | "Head"
                | "Post"
                | "PostForm"
                | "ListenAndServe"
                | "ListenAndServeTLS"
                | "Serve"
                | "ServeTLS"
        )
}

/// Whether the function around `node` has a variable called `pkg`, which hides the import. Go
/// allows the name of a package only before a dot, so any other use is a variable.
fn is_variable(pkg: &str, node: Node<'_>, ctx: &GoCtx<'_>) -> bool {
    let Some(func) = successors(Some(node), Node::parent)
        .filter(|parent| is_func(*parent))
        .last()
    else {
        return false;
    };
    let mut stack = vec![func];
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" && ctx.text(node) == pkg && !is_qualifier_or_key(node) {
            return true;
        }
        stack.extend(named_children(node));
    }
    false
}

/// Whether `node` is `http` in `http.Get` or in `deps{http: client}`.
fn is_qualifier_or_key(node: Node<'_>) -> bool {
    node.parent().is_some_and(|parent| match parent.kind() {
        "selector_expression" => true,
        "literal_element" => parent.parent().is_some_and(|element| {
            element.kind() == "keyed_element" && element.named_child(0) == Some(parent)
        }),
        _ => false,
    })
}
