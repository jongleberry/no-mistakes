use super::{bindings::type_name, factory::resolve, helpers::ROUTER_TYPES, text, Bindings, Node};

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
                    .and_then(|r| resolve(r, source, bindings))
                    .is_some_and(|ty| ty == "IApplicationBuilder" || ROUTER_TYPES.contains(&ty))
        });
    let inferred = endpoint.then_some("IEndpointRouteBuilder");
    if matches!(params.kind(), "implicit_parameter" | "identifier") {
        if let Some(name) = text(Some(params), source) {
            bindings.bind(name, inferred);
        }
        return;
    }
    let mut cursor = params.walk();
    for p in params.named_children(&mut cursor).filter(|n| n.kind() == "parameter") {
        if let Some(name) = text(p.child_by_field_name("name"), source) {
            bindings.bind(
                name,
                text(p.child_by_field_name("type"), source)
                    .and_then(type_name)
                    .or(inferred),
            );
        }
    }
}
