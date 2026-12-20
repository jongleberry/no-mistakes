use super::helpers::is_router_type;
pub(super) use super::minimal_eval::eval_builder_expr;
use std::collections::HashMap;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum BuilderState {
    Builder,
    Prefix(String),
    Tainted,
    NotBuilder,
}

#[derive(Clone)]
pub(super) struct HelperMethod<'a> {
    pub(super) param_index: usize,
    pub(super) param_name: String,
    pub(super) mounted: std::cell::Cell<bool>,
    pub(super) body: Node<'a>,
}

pub(super) fn collect_helpers<'a>(
    node: Node<'a>,
    source: &str,
) -> HashMap<String, HelperMethod<'a>> {
    let mut helpers = HashMap::new();
    let mut stack = vec![node];
    while let Some(cur) = stack.pop() {
        if matches!(
            cur.kind(),
            "method_declaration" | "local_function_statement"
        ) {
            if let Some((name, helper)) = as_helper_method(cur, source) {
                helpers.insert(name, helper);
            }
        }
        let mut cursor = cur.walk();
        stack.extend(cur.named_children(&mut cursor));
    }
    helpers
}

fn as_helper_method<'a>(node: Node<'a>, source: &str) -> Option<(String, HelperMethod<'a>)> {
    let name = source
        .get(node.child_by_field_name("name")?.byte_range())?
        .to_string();
    let params = node.child_by_field_name("parameters")?;
    let body = node.child_by_field_name("body")?;
    let mut cursor = params.walk();
    for (idx, param) in params
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
        .enumerate()
    {
        let ty = param
            .child_by_field_name("type")
            .and_then(|t| source.get(t.byte_range()))?;
        if is_router_type(ty) {
            let param_name = source
                .get(param.child_by_field_name("name")?.byte_range())?
                .to_string();
            return Some((
                name,
                HelperMethod {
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

pub(super) fn seed_method_params(method: Node<'_>, source: &str) -> HashMap<String, BuilderState> {
    method
        .child_by_field_name("parameters")
        .map_or_else(HashMap::new, |p| seed_method_params_body(p, source))
}

fn seed_method_params_body(params: Node<'_>, source: &str) -> HashMap<String, BuilderState> {
    let mut env = HashMap::new();
    let mut cursor = params.walk();
    for param in params
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
    {
        let Some(name) = param
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
        else {
            continue;
        };
        let is_router = param
            .child_by_field_name("type")
            .and_then(|t| source.get(t.byte_range()))
            .is_some_and(is_router_type);
        env.insert(
            name.to_string(),
            if is_router {
                BuilderState::Prefix(String::new())
            } else {
                BuilderState::NotBuilder
            },
        );
    }
    env
}

pub(super) fn visit_var_decl(
    node: Node<'_>,
    source: &str,
    env: &mut HashMap<String, BuilderState>,
) {
    let mut cursor = node.walk();
    for decl in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "variable_declarator")
    {
        let Some(name) = decl
            .child_by_field_name("name")
            .and_then(|n| source.get(n.byte_range()))
        else {
            continue;
        };
        let init = decl.child_by_field_name("value").or_else(|| {
            let mut c = decl.walk();
            let found = decl
                .children(&mut c)
                .find(|tok| tok.kind() == "=")
                .and_then(|eq| eq.next_named_sibling());
            found
        });
        let state = init.map_or(BuilderState::Tainted, |expr| {
            eval_builder_expr(expr, source, env)
        });
        env.insert(name.to_string(), state);
    }
}

pub(super) fn endpoint_scope(
    func: Node<'_>,
    arg: Node<'_>,
    source: &str,
    env: &HashMap<String, BuilderState>,
) -> HashMap<String, BuilderState> {
    let mut scope = env.clone();
    if arg.kind() == "lambda_expression"
        && func
            .child_by_field_name("name")
            .is_some_and(|n| &source[n.byte_range()] == "UseEndpoints")
        && func.child_by_field_name("expression").is_some_and(|recv| {
            matches!(
                eval_builder_expr(recv, source, env),
                BuilderState::Prefix(_)
            )
        })
    {
        let name = arg.child_by_field_name("parameters").and_then(|params| {
            if params.kind() == "implicit_parameter" {
                Some(params)
            } else {
                params.named_child(0)?.child_by_field_name("name")
            }
        });
        if let Some(name) = name {
            scope.insert(
                source[name.byte_range()].to_owned(),
                BuilderState::Prefix(String::new()),
            );
        }
    }
    scope
}
