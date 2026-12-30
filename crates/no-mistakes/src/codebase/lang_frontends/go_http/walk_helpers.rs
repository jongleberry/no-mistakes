fn collect_helpers<'a>(root: Node<'a>, source: &str) -> HashMap<String, GoHelper<'a>> {
    let mut helpers = HashMap::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if child.kind() != "function_declaration" {
            continue;
        }
        let (Some(name), Some(body)) = (
            child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range())),
            child.child_by_field_name("body"),
        ) else {
            continue;
        };
        let returns_router = child
            .child_by_field_name("result")
            .and_then(|r| source.get(r.byte_range()))
            .is_some_and(is_router_type);
        let (param_index, param_name) = first_router_param(child, source);
        if !param_name.is_empty() || returns_router {
            helpers.insert(
                name.to_string(),
                GoHelper {
                    param_index,
                    param_name,
                    body,
                    returns_router,
                },
            );
        }
    }
    helpers
}

fn first_router_param(func: Node<'_>, source: &str) -> (usize, String) {
    let Some(params) = func.child_by_field_name("parameters") else {
        return (0, String::new());
    };
    let mut pc = params.walk();
    let mut arg_idx = 0;
    for param in params
        .named_children(&mut pc)
        .filter(|n| n.kind() == "parameter_declaration")
    {
        let ty = param
            .child_by_field_name("type")
            .and_then(|t| source.get(t.byte_range()))
            .unwrap_or("");
        let mut inner = param.walk();
        let names: Vec<_> = param.children_by_field_name("name", &mut inner).collect();
        if is_router_type(ty) {
            if let Some(n) = names.first() {
                return (
                    arg_idx,
                    source.get(n.byte_range()).unwrap_or("").to_string(),
                );
            }
        }
        arg_idx += names.len().max(1);
    }
    (0, String::new())
}
