use super::super::Receiver;
use super::{
    bindings::type_name,
    factory::{self, receiver, resolve},
    helpers::ROUTER_TYPES,
    text, Bindings, Node, State,
};

const MINIMAL_ROUTES: &[&str] = &[
    "MapGet",
    "MapPost",
    "MapPut",
    "MapPatch",
    "MapDelete",
    "MapMethods",
];
const SHARED_METHODS: &[&str] = &[
    "GetAsync",
    "PostAsync",
    "PutAsync",
    "PatchAsync",
    "DeleteAsync",
    "SendAsync",
    "Send",
];
const HTTP_METHODS: &[&str] = &[
    "GetFromJsonAsync",
    "PostAsJsonAsync",
    "PutAsJsonAsync",
    "PatchAsJsonAsync",
    "GetStringAsync",
    "GetByteArrayAsync",
    "GetStreamAsync",
];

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
    for p in params
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
    {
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

pub(super) fn is_http_client_call(
    node: Node<'_>,
    source: &str,
    bindings: &Bindings,
    state: &mut State,
) -> bool {
    let Some(func) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_access_expression")
    else {
        return false;
    };
    let Some(raw) = text(func.child_by_field_name("name"), source) else {
        return false;
    };
    let method = raw.split('<').next().unwrap_or(raw).trim();
    let specific = HTTP_METHODS.contains(&method);
    (specific || SHARED_METHODS.contains(&method))
        && func.child_by_field_name("expression").is_some_and(|r| {
            let result = receiver(r, source, bindings, false);
            if result == Receiver::Unresolved
                && !(specific && state.client_evidence
                    || factory::possible_client(r, source, bindings))
            {
                return false;
            }
            result.report(&mut state.unresolved, r.start_position().row + 1, || {
                "C# HTTP client".to_owned()
            })
        })
}

pub(super) fn collect_minimal_route(
    node: Node<'_>,
    source: &str,
    bindings: &Bindings,
    state: &mut State,
) {
    let Some(func) = node
        .child_by_field_name("function")
        .filter(|f| f.kind() == "member_access_expression")
    else {
        return;
    };
    if !text(func.child_by_field_name("name"), source).is_some_and(|n| MINIMAL_ROUTES.contains(&n))
    {
        return;
    }
    let Some(recv) = func.child_by_field_name("expression") else {
        return;
    };
    let result = receiver(recv, source, bindings, true);
    if result == Receiver::Unresolved
        && !node
            .child_by_field_name("arguments")
            .is_some_and(|args| args.named_child_count() >= 2)
    {
        return;
    }
    state.unresolved_route |= result == Receiver::Unresolved;
    state.has_route |= result.report(&mut state.unresolved, recv.start_position().row + 1, || {
        format!(
            "C# route receiver '{}'",
            text(Some(recv), source).unwrap_or_default()
        )
    });
}
