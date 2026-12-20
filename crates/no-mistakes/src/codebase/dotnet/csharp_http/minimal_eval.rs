use super::helpers::{invocation_args, is_router_type, string_literal_value};
use super::minimal_env::BuilderState;
use crate::codebase::lang_frontends::join_route_prefix;
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn eval_builder_expr(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, BuilderState>,
) -> BuilderState {
    match expr.kind() {
        "identifier" => {
            let name = source.get(expr.byte_range()).unwrap_or("");
            env.get(name).cloned().unwrap_or_else(|| {
                if name == "app" {
                    BuilderState::Prefix(String::new())
                } else {
                    BuilderState::NotBuilder
                }
            })
        }
        "invocation_expression" => eval_builder_call(expr, source, env),
        "object_creation_expression" => {
            let ty = expr
                .child_by_field_name("type")
                .and_then(|t| source.get(t.byte_range()))
                .unwrap_or("");
            if is_router_type(ty) {
                BuilderState::Prefix(String::new())
            } else {
                BuilderState::NotBuilder
            }
        }
        "parenthesized_expression" => expr.named_child(0).map_or(BuilderState::Tainted, |inner| {
            eval_builder_expr(inner, source, env)
        }),
        _ => BuilderState::NotBuilder,
    }
}

fn eval_builder_call(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, BuilderState>,
) -> BuilderState {
    let Some(func) = expr.child_by_field_name("function") else {
        return BuilderState::Tainted;
    };
    if func.kind() != "member_access_expression" {
        return BuilderState::NotBuilder;
    }
    let member = func
        .child_by_field_name("name")
        .and_then(|n| source.get(n.byte_range()))
        .unwrap_or("");
    if matches!(member, "CreateBuilder" | "CreateSlimBuilder") {
        let text = func
            .child_by_field_name("expression")
            .and_then(|e| source.get(e.byte_range()))
            .unwrap_or("");
        return if text.contains("WebApplication") {
            BuilderState::Builder
        } else {
            BuilderState::NotBuilder
        };
    }
    if matches!(member, "Build" | "Create") {
        let Some(recv) = func.child_by_field_name("expression") else {
            return BuilderState::NotBuilder;
        };
        let text = source.get(recv.byte_range()).unwrap_or("");
        return if text.contains("WebApplication")
            || matches!(eval_builder_expr(recv, source, env), BuilderState::Builder)
        {
            BuilderState::Prefix(String::new())
        } else {
            BuilderState::NotBuilder
        };
    }
    if matches!(member, "WithTags" | "WithName" | "RequireAuthorization") {
        return func
            .child_by_field_name("expression")
            .map_or(BuilderState::Tainted, |recv| {
                eval_builder_expr(recv, source, env)
            });
    }
    if member == "MapGroup" {
        let Some(recv) = func.child_by_field_name("expression") else {
            return BuilderState::Tainted;
        };
        let BuilderState::Prefix(base) = eval_builder_expr(recv, source, env) else {
            return BuilderState::Tainted;
        };
        let args = invocation_args(expr);
        let Some(seg) = args.first().and_then(|a| string_literal_value(*a, source)) else {
            return BuilderState::Tainted;
        };
        return BuilderState::Prefix(join_route_prefix(&base, &seg));
    }
    BuilderState::NotBuilder
}
