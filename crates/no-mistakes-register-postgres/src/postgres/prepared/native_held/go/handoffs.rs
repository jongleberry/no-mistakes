//! What each function of a Go package does with the connections that it receives.
use super::super::model::{Effect, Handoffs, Param, Requests};
use super::handoff_requests::{requests, GiveUp};
use super::handoff_timing::{is_uncalled, timing};
use super::handoff_uses::{use_of, Use};
use super::package_io::requests_here;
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

#[derive(PartialEq, Eq)]
pub(super) struct Helper {
    pub(super) params: Vec<Param>,
    /// Whether the function makes a request, itself or through another one.
    pub(super) asks: bool,
}

pub(super) type Known<'a> = BTreeMap<&'a str, Helper>;

const UNREAD: Param = Param {
    effect: Effect::Unknown,
    requests: Requests::Unsure,
};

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
    let helpers = known.into_iter().map(|(name, mut helper)| {
        if !settled {
            helper.params.fill(UNREAD);
        }
        (name.to_owned(), helper.params)
    });
    Rc::new(helpers.collect())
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
        let asks = function
            .body
            .is_some_and(|body| asks(body, function.ctx, known));
        let params: Vec<_> = function
            .params
            .iter()
            .map(|param| match (param, function.body) {
                (Some("_"), Some(body)) => Param {
                    effect: Effect::Keeps,
                    requests: requests(body, "_", &[], function.ctx, known),
                },
                (Some(name), Some(body)) => read_param(body, name, function.ctx, known),
                _ => UNREAD,
            })
            .collect();
        next.entry(function.name)
            .and_modify(|other: &mut Helper| {
                other.asks |= asks;
                if other.params != params {
                    other.params.fill(UNREAD);
                }
            })
            .or_insert(Helper { params, asks });
    }
    next
}

fn asks<'a>(body: Node<'a>, ctx: &GoCtx<'a>, known: &Known<'a>) -> bool {
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if is_uncalled(node) {
            continue;
        }
        if node.kind() == "call_expression" {
            let callee = node.child_by_field_name("function");
            let callee = callee.filter(|callee| callee.kind() == "identifier");
            let through = callee.is_some_and(|callee| {
                known
                    .get(ctx.text(callee))
                    .is_some_and(|helper| helper.asks)
            });
            if through || requests_here(node, ctx) {
                return true;
            }
        }
        stack.extend(named_children(node));
    }
    false
}

fn read_param<'a>(body: Node<'a>, name: &str, ctx: &GoCtx<'a>, known: &Known<'a>) -> Param {
    let mut effect = Effect::Keeps;
    let mut give_ups = Vec::new();
    let mut stack = vec![body];
    while let Some(node) = stack.pop() {
        if node.kind() == "identifier" && ctx.text(node) == name {
            // After `tx, _ := tx.Begin(ctx)` the name no longer stands for what was passed in.
            if is_assigned(node) {
                return UNREAD;
            }
            let (found, give_up) = match use_of(node, ctx, known) {
                Use::Keeps => (Effect::Keeps, None),
                Use::Releases(call) => (timing(call, body), Some((call, true))),
                Use::Unread => (Effect::Unknown, Some((node, false))),
            };
            give_ups.extend(give_up.map(|(node, releases)| GiveUp { node, releases }));
            if rank(found) > rank(effect) {
                effect = found;
            }
        }
        stack.extend(named_children(node));
    }
    Param {
        effect,
        requests: requests(body, name, &give_ups, ctx, known),
    }
}

/// Whether `node` is given a new value or declared again where it stands.
fn is_assigned(node: Node<'_>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    let is_left =
        |list: Node<'_>, statement: Node<'_>| statement.child_by_field_name("left") == Some(list);
    match parent.kind() {
        "expression_list" => parent
            .parent()
            .is_some_and(|statement| is_left(parent, statement)),
        "var_spec" => {
            let mut cursor = parent.walk();
            let mut names = parent.children_by_field_name("name", &mut cursor);
            names.any(|name| name == node)
        }
        _ => false,
    }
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
