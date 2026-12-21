use super::{classify_typed, text, Bindings, Node};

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
                && f.child_by_field_name("expression").is_some_and(|r| {
                    super::is_router_expr(r, source, bindings)
                        || text(Some(r), source)
                            .is_some_and(|n| bindings.visible.applications.contains(n))
                })
        });
    if matches!(params.kind(), "implicit_parameter" | "identifier") {
        if let Some(name) = text(Some(params), source) {
            if endpoint {
                bindings.set_router(name);
            } else {
                bindings.remove_all(name);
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
