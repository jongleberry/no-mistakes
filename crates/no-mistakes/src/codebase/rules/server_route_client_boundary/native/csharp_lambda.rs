use super::{Bindings, Node, classify_typed, text};

pub(super) fn collect_lambda_params(node: Node<'_>, source: &str, bindings: &mut Bindings) {
    let Some(params) = node.child_by_field_name("parameters") else {
        return;
    };
    let endpoint = node
        .parent()
        .filter(|n| n.kind() == "argument")
        .and_then(|n| n.parent()?.parent()?.child_by_field_name("function"))
        .is_some_and(|f| {
            text(f.child_by_field_name("name"), source) == Some("UseEndpoints")
                && f.child_by_field_name("expression")
                    .is_some_and(|r| is_endpoint_receiver(r, source, bindings))
        });
    if matches!(params.kind(), "implicit_parameter" | "identifier") {
        if let Some(name) = text(Some(params), source) {
            if endpoint {
                bindings.set_router(name);
            } else {
                bindings.remove_all(name);
                bindings.visible.declared.insert(name.to_owned());
            }
        }
        return;
    }
    let mut cursor = params.walk();
    for p in params
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
    {
        if let Some(name) = text(p.child_by_field_name("name"), source) {
            if endpoint && p.child_by_field_name("type").is_none() {
                bindings.set_router(name);
            } else {
                classify_typed(name, p.child_by_field_name("type"), source, bindings);
            }
        }
    }
}

fn is_endpoint_receiver(node: Node<'_>, source: &str, bindings: &Bindings) -> bool {
    if super::is_router_expr(node, source, bindings) {
        return true;
    }
    let app = if node.kind() == "invocation_expression" {
        let Some(function) = node.child_by_field_name("function") else {
            return false;
        };
        if text(function.child_by_field_name("name"), source) != Some("UseRouting") {
            return false;
        }
        function.child_by_field_name("expression")
    } else {
        Some(node)
    };
    text(app, source).is_some_and(|name| bindings.visible.applications.contains(name))
}
