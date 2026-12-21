use super::{
    is_router_expr, is_server_router_type_name, is_url_session_expr, is_url_session_type_name,
    prop_name, property_type_and_init, text, unwrap_type_name, Bindings, Node,
};

pub(super) fn collect_scope_bindings(
    node: Node<'_>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let mut bc = node.walk();
    for bound in node.children_by_field_name("bound_identifier", &mut bc) {
        if let Some(name) = text(Some(bound), source) {
            let eq_rhs = bound
                .next_sibling()
                .filter(|s| s.kind() == "=")
                .and_then(|eq| eq.next_named_sibling());
            if let Some(init) = eq_rhs {
                apply_binding(name, None, Some(init), source, sessions, routers);
            }
        }
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        match child.kind() {
            "parameter" => record_param_binding(child, source, sessions, routers),
            "class_body" => {
                sessions.members.clear();
                sessions.uncertain_members.clear();
                routers.members.clear();
                let mut cc = child.walk();
                for member in child
                    .named_children(&mut cc)
                    .filter(|m| m.kind() == "property_declaration")
                {
                    record_property_binding(member, source, sessions, routers);
                    if let Some(name) = prop_name(member, source) {
                        if sessions.uncertain.contains(name) {
                            sessions.uncertain_members.insert(name.to_owned());
                        }
                        for env in [&mut *sessions, &mut *routers] {
                            if env.visible.contains(name) {
                                env.members.insert(name.to_owned());
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn record_param_binding(
    param: Node<'_>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let (mut name, mut ty) = (None, None);
    let mut pc = param.walk();
    for part in param.named_children(&mut pc) {
        if part.kind() == "simple_identifier" {
            name = text(Some(part), source);
        } else if let Some(found) = unwrap_type_name(part, source) {
            ty = Some(found);
        }
    }
    let Some(name) = name else { return };
    apply_binding(name, ty, None, source, sessions, routers);
}

pub(super) fn record_property_binding(
    node: Node<'_>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let Some(name) = prop_name(node, source) else {
        return;
    };
    let (ty, init) = property_type_and_init(node, source);
    apply_binding(name, ty, init, source, sessions, routers);
}

fn apply_binding(
    name: &str,
    ty: Option<&str>,
    init: Option<Node<'_>>,
    source: &str,
    sessions: &mut Bindings,
    routers: &mut Bindings,
) {
    let uncertain = ty.is_none() && init.is_some_and(|n| super::values::mentions_session(n, source, sessions));
    sessions.uncertain.remove(name);
    if ty.is_some_and(is_url_session_type_name)
        || init.is_some_and(|expr| is_url_session_expr(expr, source, sessions))
    {
        sessions.visible.insert(name.to_string());
        routers.visible.remove(name);
    } else if ty.is_some_and(is_server_router_type_name)
        || init.is_some_and(|expr| is_router_expr(expr, source, routers))
    {
        routers.visible.insert(name.to_string());
        sessions.visible.remove(name);
    } else {
        if uncertain {
            sessions.uncertain.insert(name.to_owned());
        }
        sessions.visible.remove(name);
        routers.visible.remove(name);
    }
}
