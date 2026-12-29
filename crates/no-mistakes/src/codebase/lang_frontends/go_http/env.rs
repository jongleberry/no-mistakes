use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, normalize_http_method};
use std::collections::HashMap;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RouterState {
    Prefix(String),
    // A group parameter can already carry a mount from another file.
    PartialGroup(String),
    Inline(String),
    Tainted,
    NotRouter,
}

impl RouterState {
    pub(super) fn nested(self, segment: &str) -> Self {
        match self {
            Self::Prefix(base) => Self::Prefix(join_route_prefix(&base, segment)),
            Self::PartialGroup(base) => Self::PartialGroup(join_route_prefix(&base, segment)),
            _ => Self::Tainted,
        }
    }
}

#[derive(Clone)]
pub(super) struct GoHelper<'a> {
    pub(super) param_index: usize,
    pub(super) param_name: String,
    pub(super) body: Node<'a>,
    pub(super) returns_router: bool,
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
        "parenthesized_expression" => string_literal(node.named_child(0)?, source),
        _ => None,
    }
}

pub(super) fn mux_verb(name: &str) -> Option<&'static str> {
    match name {
        "Get" | "GET" => Some("GET"),
        "Post" | "POST" => Some("POST"),
        "Put" | "PUT" => Some("PUT"),
        "Patch" | "PATCH" => Some("PATCH"),
        "Delete" | "DELETE" => Some("DELETE"),
        "Head" | "HEAD" => Some("HEAD"),
        "Options" | "OPTIONS" => Some("OPTIONS"),
        "Connect" | "CONNECT" => Some("CONNECT"),
        "Trace" | "TRACE" => Some("TRACE"),
        _ => None,
    }
}

pub(super) fn parse_go_pattern(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    if let Some((verb, rest)) = trimmed.split_once(char::is_whitespace) {
        if matches!(
            verb,
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "CONNECT" | "TRACE"
        ) {
            let path = rest.trim();
            if path.starts_with('/') {
                return Some((normalize_http_method(verb), path.to_string()));
            }
            return None;
        }
    }
    trimmed
        .starts_with('/')
        .then(|| ("*".to_string(), trimmed.to_string()))
}

pub(super) fn is_router_type(raw: &str) -> bool {
    let cleaned = raw.trim().trim_start_matches('*');
    let short = cleaned.rsplit('.').next().unwrap_or(cleaned);
    matches!(
        cleaned,
        "http.ServeMux"
            | "http.Handler"
            | "chi.Router"
            | "chi.Mux"
            | "gin.Engine"
            | "gin.IRouter"
            | "gin.IRoutes"
            | "gin.RouterGroup"
            | "echo.Echo"
            | "echo.Group"
            | "fiber.App"
            | "fiber.Router"
    ) || matches!(
        short,
        "Router" | "ServeMux" | "RouterGroup" | "Engine" | "Echo" | "Group" | "App"
    )
}

pub(super) fn seed_params(func: Node<'_>, source: &str) -> HashMap<String, RouterState> {
    let mut env = HashMap::new();
    let Some(params) = func.child_by_field_name("parameters") else {
        return env;
    };
    let mut cursor = params.walk();
    for param in params
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter_declaration")
    {
        let ty = param
            .child_by_field_name("type")
            .and_then(|t| source.get(t.byte_range()))
            .unwrap_or("");
        let state = super::fields::declared_router(ty);
        let mut inner = param.walk();
        for name in param.children_by_field_name("name", &mut inner) {
            if let Some(id) = source.get(name.byte_range()) {
                env.insert(id.to_string(), state.clone());
            }
        }
    }
    env
}

pub(super) fn eval_receiver(
    expr: Node<'_>,
    source: &str,
    env: &HashMap<String, RouterState>,
) -> RouterState {
    match expr.kind() {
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
                if field == "Group" {
                    let Some(recv) = func.child_by_field_name("operand") else {
                        return RouterState::Tainted;
                    };
                    let parent = eval_receiver(recv, source, env);
                    let Some(seg) = expr
                        .child_by_field_name("arguments")
                        .and_then(|args| args.named_child(0))
                        .and_then(|first| string_literal(first, source))
                    else {
                        return RouterState::Tainted;
                    };
                    return parent.nested(&seg);
                }
            }
            RouterState::NotRouter
        }
        "parenthesized_expression" => expr.named_child(0).map_or(RouterState::Tainted, |inner| {
            eval_receiver(inner, source, env)
        }),
        _ => RouterState::NotRouter,
    }
}
