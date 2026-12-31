use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, normalize_http_method};
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) const RETURN_SLOT: usize = usize::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RouterCallRef {
    pub(super) pkg: Option<String>,
    pub(super) receiver_type: Option<String>,
    pub(super) name: String,
    pub(super) line: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RouterState {
    Prefix(String),
    // A group parameter can already carry a mount from another file.
    PartialGroup(String),
    // Keep the declaration's receiver semantics when tracing a parameter.
    Parameter(usize, Box<RouterState>),
    Variadic(usize),
    Bound(Vec<RouterState>),
    Returned(RouterCallRef),
    UnknownParameter,
    Inline(String),
    Tainted,
    NotRouter,
}

impl RouterState {
    pub(super) fn is_router(&self) -> bool {
        matches!(
            self,
            Self::Prefix(_)
                | Self::PartialGroup(_)
                | Self::Parameter(..)
                | Self::UnknownParameter
                | Self::Tainted
        )
    }

    // An empty path on a parameter only identifies a route once the caller
    // supplies the group. Keep it in the summary until linking.
    pub(super) fn pending_root(&self) -> bool {
        self.slot().is_some() && matches!(self.concrete(), Self::PartialGroup(_))
    }

    pub(super) fn nested(self, segment: &str) -> Self {
        match self {
            Self::Prefix(base) => Self::Prefix(join_route_prefix(&base, segment)),
            Self::PartialGroup(base) => Self::PartialGroup(join_route_prefix(&base, segment)),
            Self::Parameter(i, base) => Self::Parameter(i, Box::new(base.nested(segment))),
            Self::UnknownParameter => Self::UnknownParameter,
            _ => Self::Tainted,
        }
    }
}

#[derive(Clone)]
pub(super) struct GoHelper<'a> {
    pub(super) params: HashMap<String, RouterState>,
    pub(super) body: Node<'a>,
    pub(super) returns_router: bool,
    pub(super) unknown_return: bool,
}

pub(super) fn first_expression(node: Node<'_>) -> Option<Node<'_>> {
    node.named_children(&mut node.walk())
        .find(|n| n.kind() != "comment")
}

pub(super) fn string_literal(node: Node<'_>, source: &str) -> Option<String> {
    match node.kind() {
        "interpreted_string_literal" => source
            .get(node.byte_range())?
            .strip_prefix('"')?
            .strip_suffix('"')
            .map(str::to_string),
        "raw_string_literal" => source
            .get(node.byte_range())?
            .strip_prefix('`')?
            .strip_suffix('`')
            .map(str::to_string),
        "parenthesized_expression" => string_literal(first_expression(node)?, source),
        _ => None,
    }
}

include!("parameters.rs");

pub(super) fn eval_receiver(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
) -> RouterState {
    match expr.kind() {
        "index_expression" => indexed_group(expr, source, env),
        "variadic_argument" => expr
            .named_child(0)
            .map_or(RouterState::NotRouter, |n| eval_receiver(n, source, env)),
        "selector_expression" => env
            .get(&source[expr.byte_range()])
            .cloned()
            .unwrap_or(RouterState::NotRouter),
        "identifier" => {
            let name = source.get(expr.byte_range()).unwrap_or("");
            if let Some(RouterState::Inline(owner)) = env.get(name) {
                return env.get(owner).cloned().unwrap_or(RouterState::NotRouter);
            }
            env.get(name).cloned().unwrap_or_else(|| {
                if matches!(name, "http" | "mux" | "r" | "g" | "e" | "app") {
                    RouterState::Prefix(String::new())
                } else {
                    RouterState::NotRouter
                }
            })
        }
        "call_expression" => {
            let Some(func) = expr.child_by_field_name("function") else {
                return RouterState::NotRouter;
            };
            if super::constructors::is_router(func, source) {
                return RouterState::Prefix(String::new());
            }
            if func.kind() == "selector_expression" {
                let field = func
                    .child_by_field_name("field")
                    .and_then(|n| source.get(n.byte_range()))
                    .unwrap_or("");
                if field == "With" {
                    let Some(base) = super::constructors::inline_base(expr, source) else {
                        return RouterState::NotRouter;
                    };
                    // Never accept a With receiver just because its name looks like a router.
                    if base.kind() == "identifier" && !env.contains_key(&source[base.byte_range()])
                    {
                        return RouterState::NotRouter;
                    }
                    return eval_receiver(base, source, env);
                }
                if field == "Group" || field == "PathPrefix" {
                    let Some(recv) = func.child_by_field_name("operand") else {
                        return RouterState::NotRouter;
                    };
                    let parent = eval_receiver(recv, source, env);
                    if !parent.is_router() {
                        return RouterState::NotRouter;
                    }
                    let Some(seg) = expr
                        .child_by_field_name("arguments")
                        .and_then(first_expression)
                        .and_then(|first| string_literal(first, source))
                    else {
                        return RouterState::Tainted;
                    };
                    return parent.nested(&seg);
                }
                if field == "Subrouter" {
                    let Some(recv) = func.child_by_field_name("operand") else {
                        return RouterState::NotRouter;
                    };
                    return eval_receiver(recv, source, env);
                }
            }
            RouterState::NotRouter
        }
        "parenthesized_expression" => first_expression(expr)
            .map_or(RouterState::NotRouter, |inner| {
                eval_receiver(inner, source, env)
            }),
        _ => RouterState::NotRouter,
    }
}
