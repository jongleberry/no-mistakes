use super::labeled_args;
use crate::codebase::lang_frontends::join_route_prefix;
use std::collections::HashMap;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BuilderState {
    Prefix(String),
    Tainted,
    NotBuilder,
}

#[derive(Clone)]
pub(super) struct SwiftHelper<'a> {
    pub(super) param_index: usize,
    pub(super) param_name: String,
    pub(super) mounted: std::cell::Cell<bool>,
    pub(super) body: Node<'a>,
}

pub(super) fn collect_helpers<'a>(
    root: Node<'a>,
    source: &str,
) -> HashMap<String, SwiftHelper<'a>> {
    let mut helpers = HashMap::new();
    visit_helpers(root, source, &mut helpers);
    helpers
}

fn visit_helpers<'a>(node: Node<'a>, source: &str, out: &mut HashMap<String, SwiftHelper<'a>>) {
    if node.kind() == "function_declaration" {
        if let Some((name, helper)) = as_helper(node, source) {
            out.insert(name, helper);
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        visit_helpers(child, source, out);
    }
}

fn as_helper<'a>(func: Node<'a>, source: &str) -> Option<(String, SwiftHelper<'a>)> {
    let name = source
        .get(func.child_by_field_name("name")?.byte_range())?
        .trim()
        .to_string();
    let body = func.child_by_field_name("body")?;
    let mut cursor = func.walk();
    for (idx, param) in func
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
        .enumerate()
    {
        if is_router_type(param_type_text(param, source)) {
            let param_name = param_name_text(param, source)?;
            return Some((
                name,
                SwiftHelper {
                    param_index: idx,
                    param_name,
                    mounted: std::cell::Cell::new(false),
                    body,
                },
            ));
        }
    }
    None
}

pub(super) fn seed_params(func: Node<'_>, source: &str) -> HashMap<String, BuilderState> {
    let mut env = HashMap::new();
    let mut cursor = func.walk();
    for param in func
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
    {
        let Some(name) = param_name_text(param, source) else {
            continue;
        };
        let state = if is_router_type(param_type_text(param, source)) {
            BuilderState::Prefix(String::new())
        } else {
            BuilderState::NotBuilder
        };
        env.insert(name, state);
    }
    env
}

fn param_name_text(param: Node<'_>, source: &str) -> Option<String> {
    let node = param.child_by_field_name("name").or_else(|| {
        param
            .named_children(&mut param.walk())
            .filter(|n| n.kind() == "simple_identifier")
            .last()
    })?;
    Some(source.get(node.byte_range())?.trim().to_string())
}

fn param_type_text<'a>(param: Node<'_>, source: &'a str) -> &'a str {
    param
        .child_by_field_name("type")
        .and_then(|t| source.get(t.byte_range()))
        .or_else(|| {
            param
                .named_children(&mut param.walk())
                .find(|n| matches!(n.kind(), "user_type" | "optional_type"))
                .and_then(|t| source.get(t.byte_range()))
        })
        .unwrap_or("")
}

fn is_router_type(raw: &str) -> bool {
    let cleaned = raw
        .trim()
        .trim_end_matches('?')
        .split('<')
        .next()
        .unwrap_or("");
    let short = cleaned.rsplit('.').next().unwrap_or(cleaned);
    matches!(
        cleaned,
        "Application"
            | "RoutesBuilder"
            | "Router"
            | "RouterGroup"
            | "Vapor.Application"
            | "Vapor.RoutesBuilder"
            | "Hummingbird.Router"
            | "Hummingbird.RouterGroup"
    ) || matches!(short, "RoutesBuilder" | "RouterGroup")
}

pub(super) fn eval_builder(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, BuilderState>,
) -> BuilderState {
    match expr.kind() {
        "simple_identifier" => env
            .get(source.get(expr.byte_range()).unwrap_or("").trim())
            .cloned()
            .unwrap_or(BuilderState::NotBuilder),
        "call_expression" => eval_builder_call(expr, source, env),
        _ => BuilderState::NotBuilder,
    }
}

fn eval_builder_call(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, BuilderState>,
) -> BuilderState {
    let Some(callee) = expr.named_child(0) else {
        return BuilderState::NotBuilder;
    };
    if callee.kind() == "simple_identifier" {
        let name = source.get(callee.byte_range()).unwrap_or("").trim();
        return if matches!(name, "Router" | "Application") {
            BuilderState::Prefix(String::new())
        } else {
            BuilderState::NotBuilder
        };
    }
    if callee.kind() == "navigation_expression" {
        let Some((recv, member)) = super::navigation_parts(callee, source) else {
            return BuilderState::NotBuilder;
        };
        if matches!(member.as_str(), "grouped" | "group") {
            let BuilderState::Prefix(base) = eval_builder(recv, source, env) else {
                return BuilderState::Tainted;
            };
            let args = labeled_args(expr, source);
            let Some(prefix) = super::routes_calls::join_literal_segments(&args, source) else {
                return BuilderState::Tainted;
            };
            return BuilderState::Prefix(join_route_prefix(&base, &prefix));
        }
    }
    BuilderState::NotBuilder
}
