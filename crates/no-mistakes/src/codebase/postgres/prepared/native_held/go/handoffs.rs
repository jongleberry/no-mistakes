//! What each function of a Go package does with the connections that it receives.
use super::super::model::{Effect, Handoffs};
use super::handoff_timing::timing;
use super::paths::named_children;
use super::GoCtx;
use std::collections::BTreeMap;
use std::rc::Rc;
use tree_sitter::Node;

struct Function<'a, 'c> {
    name: &'a str,
    /// `None` for a variadic parameter, which is not followed.
    params: Vec<Option<&'a str>>,
    body: Option<Node<'a>>,
    ctx: &'c GoCtx<'a>,
}

type Known<'a> = BTreeMap<&'a str, Vec<Effect>>;

/// Follows the functions of all the files, until what one says about another stops changing.
pub(super) fn collect<'a>(files: &[(Node<'a>, &GoCtx<'a>)]) -> Handoffs {
    let functions: Vec<_> = files
        .iter()
        .flat_map(|&(root, ctx)| {
            let declared = named_children(root).into_iter();
            declared.filter_map(move |node| function(node, ctx))
        })
        .collect();
    let mut known = Known::new();
    let mut settled = false;
    for _ in 0..functions.len().saturating_add(2) {
        let next = pass(&functions, &known);
        settled = next == known;
        known = next;
        if settled {
            break;
        }
    }
    let effects = known.into_iter().map(|(name, mut effects)| {
        if !settled {
            effects.fill(Effect::Unknown);
        }
        (name.to_owned(), effects)
    });
    Rc::new(effects.collect())
}

fn function<'a, 'c>(node: Node<'a>, ctx: &'c GoCtx<'a>) -> Option<Function<'a, 'c>> {
    if node.kind() != "function_declaration" {
        return None;
    }
    let mut params = Vec::new();
    for param in named_children(node.child_by_field_name("parameters")?) {
        let mut cursor = param.walk();
        let names = param.children_by_field_name("name", &mut cursor);
        let names: Vec<_> = names.map(|name| Some(ctx.text(name))).collect();
        match param.kind() {
            "parameter_declaration" if names.is_empty() => params.push(Some("_")),
            "parameter_declaration" => params.extend(names),
            "variadic_parameter_declaration" => params.push(None),
            _ => {}
        }
    }
    Some(Function {
        name: ctx.text(node.child_by_field_name("name")?),
        params,
        body: node.child_by_field_name("body"),
        ctx,
    })
}

/// Files with different build tags can declare one name twice. Where they differ, nothing is known.
fn pass<'a>(functions: &[Function<'a, '_>], known: &Known<'a>) -> Known<'a> {
    let mut next = Known::new();
    for function in functions {
        let effects: Vec<_> = function
            .params
            .iter()
            .map(|param| match (param, function.body) {
                (Some("_"), _) => Effect::Keeps,
                (Some(name), Some(body)) => param_effect(body, name, function.ctx, known),
                _ => Effect::Unknown,
            })
            .collect();
        next.entry(function.name)
            .and_modify(|other| {
                if *other != effects {
                    other.fill(Effect::Unknown);
                }
            })
            .or_insert(effects);
    }
    next
}

fn param_effect<'a>(body: Node<'a>, name: &str, ctx: &GoCtx<'a>, known: &Known<'a>) -> Effect {
    let mut found = Effect::Keeps;
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" && ctx.text(node) == name {
            let effect = use_effect(node, body, ctx, known);
            if rank(effect) > rank(found) {
                found = effect;
            }
        }
        stack.extend(named_children(node));
    }
    found
}

/// A release that is certain says more than a use that is not followed.
fn rank(effect: Effect) -> u8 {
    match effect {
        Effect::Keeps => 0,
        Effect::Unknown => 1,
        Effect::ReleasesAtReturn => 2,
        Effect::ReleasesDuring => 3,
    }
}

fn use_effect<'a>(node: Node<'a>, body: Node<'a>, ctx: &GoCtx<'a>, known: &Known<'a>) -> Effect {
    let Some(parent) = node.parent() else {
        return Effect::Unknown;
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
                    call_of(parent).map_or(Effect::Unknown, |call| timing(call, body))
                }
                "Hijack" => Effect::Unknown,
                _ => Effect::Keeps,
            }
        }
        "argument_list" => passed_on(node, parent, body, ctx, known),
        "binary_expression" => Effect::Keeps,
        _ => Effect::Unknown,
    }
}

/// What happens to a connection that one helper passes to another.
fn passed_on<'a>(
    node: Node<'a>,
    args: Node<'a>,
    body: Node<'a>,
    ctx: &GoCtx<'a>,
    known: &Known<'a>,
) -> Effect {
    let Some(call) = args.parent() else {
        return Effect::Unknown;
    };
    let callee = call.child_by_field_name("function");
    let callee = callee.filter(|callee| callee.kind() == "identifier");
    let index = named_children(args).iter().position(|arg| *arg == node);
    let inner = callee
        .and_then(|callee| known.get(ctx.text(callee)))
        .zip(index)
        .and_then(|(effects, index)| effects.get(index).copied());
    match inner {
        Some(Effect::Keeps) => Effect::Keeps,
        Some(Effect::ReleasesDuring | Effect::ReleasesAtReturn) => timing(call, body),
        _ => Effect::Unknown,
    }
}
