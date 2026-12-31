use super::{children, route_pairs_from_facts, LangFileFacts, Mapping, NativeRouteFact, Node};
#[path = "spring/mapping.rs"]
mod mapping;
use mapping::mapping;
pub(in crate::codebase::lang_frontends) fn spring(
    root: Node<'_>,
    source: &str,
    file: &mut LangFileFacts,
) {
    visit(root, source, file);
    file.route_handlers = route_pairs_from_facts(&file.routes);
}

fn mount_only(route: &Mapping, prefix: &Mapping, handler: &str, file: &mut LangFileFacts) {
    let Some(gap_line) = prefix.gap_line.or(route.gap_line) else {
        return;
    };
    for method in route.merged_methods(prefix) {
        file.mount_handlers.entry(gap_line).or_default().insert((
            file.path.clone(),
            NativeRouteFact {
                method: method.clone(),
                path: String::new(),
                handler: handler.into(),
                line: route.line,
                implicit_head: method == "GET",
            },
        ));
    }
}

fn visit(node: Node<'_>, source: &str, file: &mut LangFileFacts) {
    let mut prefix = Mapping {
        paths: vec![String::new()],
        ..Default::default()
    };
    if let Some(mapping) = mapping(node, source, file) {
        prefix = mapping;
        if prefix.paths.is_empty() || prefix.gap_line.is_some() {
            if !prefix.paths.iter().any(|path| path.is_empty()) {
                prefix.paths.push(String::new());
            }
        }
    }
    for child in children(node) {
        match child.kind() {
            "class_body" | "interface_body" | "enum_body" => {
                for member in children(child) {
                    match member.kind() {
                        "method_declaration" | "function_declaration" => {
                            let Some(route) = mapping(member, source, file) else {
                                continue;
                            };
                            if let Some(name) = member.child_by_field_name("name") {
                                let bare = !route.path_argument;
                                let effective;
                                let prefix = if bare && prefix.gap_line.is_some() {
                                    effective = Mapping {
                                        paths: prefix
                                            .paths
                                            .iter()
                                            .filter(|path| !path.is_empty())
                                            .cloned()
                                            .collect(),
                                        ..prefix.clone()
                                    };
                                    &effective
                                } else {
                                    &prefix
                                };
                                if !route.paths.is_empty()
                                    && route
                                        .paths
                                        .iter()
                                        .chain(&prefix.paths)
                                        .any(|p| !p.is_empty())
                                {
                                    route.emit(prefix, &source[name.byte_range()], file);
                                } else {
                                    mount_only(&route, prefix, &source[name.byte_range()], file);
                                }
                            }
                        }
                        "class_declaration" | "interface_declaration" | "object_declaration" => {
                            visit(member, source, file);
                        }
                        _ => {}
                    }
                }
            }
            "class_declaration"
            | "interface_declaration"
            | "object_declaration"
            | "record_declaration"
            | "enum_declaration" => visit(child, source, file),
            _ => {}
        }
    }
}
