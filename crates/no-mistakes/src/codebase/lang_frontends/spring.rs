use super::{children, route_pairs_from_facts, LangFileFacts, Mapping, Node};
pub(in crate::codebase::lang_frontends) fn spring(
    root: Node<'_>,
    source: &str,
    file: &mut LangFileFacts,
) {
    visit(root, source, file);
    file.route_handlers = route_pairs_from_facts(&file.routes);
}

fn visit(node: Node<'_>, source: &str, file: &mut LangFileFacts) {
    let mut prefix = Mapping {
        paths: vec![String::new()],
        ..Default::default()
    };
    if let Some(mapping) = mapping(node, source, file) {
        prefix = mapping;
        if prefix.paths.is_empty() {
            prefix.paths.push(String::new());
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
                                // Bare mappings only contribute when the class supplies a path.
                                if route
                                    .paths
                                    .iter()
                                    .chain(&prefix.paths)
                                    .any(|p| !p.is_empty())
                                {
                                    route.emit(&prefix, &source[name.byte_range()], file);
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

fn mapping(node: Node<'_>, source: &str, file: &mut LangFileFacts) -> Option<Mapping> {
    let Some(modifiers) = children(node).find(|n| n.kind() == "modifiers") else {
        return detached_prefix(node, source, file);
    };
    for annotation in
        children(modifiers).filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
    {
        let first = children(annotation).next()?;
        let call = if first.kind() == "constructor_invocation" {
            first
        } else {
            annotation
        };
        let name = children(call).next()?;
        let raw = source[name.byte_range()]
            .rsplit('.')
            .next()?
            .strip_suffix("Mapping");
        let mut result = Mapping {
            line: annotation.start_position().row + 1,
            ..Default::default()
        };
        match raw {
            Some("Request") => {}
            Some(verb @ ("Get" | "Post" | "Put" | "Patch" | "Delete")) => {
                result.methods.push(verb.to_ascii_uppercase());
            }
            _ => continue,
        }
        let mut has_path = false;
        for arg in children(call).skip(1).flat_map(children) {
            let parts = children(arg).collect::<Vec<_>>();
            let (key, val) = match (arg.kind(), parts.as_slice()) {
                ("element_value_pair" | "value_argument", [key, value]) => {
                    (&source[key.byte_range()], *value)
                }
                ("value_argument", [value]) => ("value", *value),
                _ => ("value", arg),
            };
            let paths = matches!(key, "path" | "value");
            if !paths && key != "method" {
                continue;
            }
            has_path |= paths;
            let values = if matches!(
                val.kind(),
                "element_value_array_initializer" | "collection_literal"
            ) {
                children(val).collect()
            } else {
                vec![val]
            };
            for v in values {
                let text = &source[v.byte_range()];
                if paths
                    && v.kind() == "string_literal"
                    && !text.contains('$')
                    && !text.starts_with("\"\"\"")
                {
                    result
                        .paths
                        .push(text.trim_matches('"').replace(r"\\", r"\"));
                } else if !paths {
                    let method = text
                        .strip_prefix("RequestMethod.")
                        .or_else(|| {
                            text.strip_prefix(
                                "org.springframework.web.bind.annotation.RequestMethod.",
                            )
                        })
                        .unwrap_or(text);
                    if matches!(
                        method,
                        "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS" | "TRACE"
                    ) {
                        result.methods.push(method.into());
                        continue;
                    }
                    file.route_diagnostics.push((
                        result.line,
                        "Spring mapping method is unresolved. Matching all HTTP methods.".into(),
                    ));
                    result.methods.push("*".into());
                } else {
                    file.route_diagnostics
                        .push((result.line, "Spring mapping path is not a literal".into()));
                }
            }
        }
        if !has_path {
            result.paths.push(String::new());
        }
        return Some(result);
    }
    None
}

// After a top-level property Kotlin can parse stacked class annotations as
// a separate expression. Only accept an adjacent, parenthesized mapping.
fn detached_prefix(node: Node<'_>, source: &str, file: &mut LangFileFacts) -> Option<Mapping> {
    if node.kind() != "class_declaration" {
        return None;
    }
    let mut expr = node.prev_named_sibling()?;
    while expr.kind() == "annotated_expression" {
        let annotation = children(expr).next()?;
        let value = children(expr).nth(1)?;
        if &source[annotation.byte_range()] == "@RequestMapping"
            && value.kind() == "parenthesized_expression"
        {
            let line = annotation.start_position().row + 1;
            let mut prefix = Mapping {
                line,
                ..Default::default()
            };
            let literal = children(value).next()?;
            let raw = &source[literal.byte_range()];
            if literal.kind() == "string_literal" && !raw.contains('$') {
                prefix
                    .paths
                    .push(raw.trim_matches('"').replace(r"\\", r"\"));
            } else {
                file.route_diagnostics
                    .push((line, "Spring mapping path is not a literal".into()));
            }
            return Some(prefix);
        }
        expr = value;
    }
    None
}
