use super::super::{children, LangFileFacts, Mapping, Node};

fn interface(node: Node<'_>, source: &str) -> bool {
    if node.kind() == "interface_declaration" {
        return true;
    }
    if node.kind() != "class_declaration" {
        return false;
    }
    let mut cursor = node.walk();
    let found = node
        .children(&mut cursor)
        .any(|child| child.kind() == "interface" || &source[child.byte_range()] == "interface");
    found
}

fn annotation_call<'a>(annotation: Node<'a>) -> Option<Node<'a>> {
    let first = children(annotation).next()?;
    Some(if first.kind() == "constructor_invocation" {
        first
    } else {
        annotation
    })
}

fn annotation_name<'s>(annotation: Node<'_>, source: &'s str) -> Option<&'s str> {
    children(annotation_call(annotation)?)
        .next()
        .map(|name| &source[name.byte_range()])
}

fn feign_annotation(name: &str) -> bool {
    name.trim_start_matches('@').rsplit('.').next() == Some("FeignClient")
}

fn has_feign(modifiers: Node<'_>, source: &str) -> bool {
    children(modifiers)
        .filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
        .filter_map(|annotation| annotation_name(annotation, source))
        .any(feign_annotation)
}

pub(super) fn mapping(node: Node<'_>, source: &str, file: &mut LangFileFacts) -> Option<Mapping> {
    let Some(modifiers) = children(node).find(|n| n.kind() == "modifiers") else {
        return detached_prefix(node, source, file);
    };
    let client_interface = interface(node, source) && has_feign(modifiers, source);
    for annotation in
        children(modifiers).filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
    {
        let Some(name) = annotation_name(annotation, source) else {
            continue;
        };
        let raw = name.rsplit('.').next()?.strip_suffix("Mapping");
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
        for arg in children(annotation_call(annotation)?)
            .skip(1)
            .flat_map(children)
        {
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
                    let class_mapping = matches!(
                        node.kind(),
                        "class_declaration"
                            | "interface_declaration"
                            | "object_declaration"
                            | "record_declaration"
                            | "enum_declaration"
                    );
                    if !(client_interface && class_mapping) {
                        file.route_diagnostics
                            .push((result.line, "Spring mapping path is not a literal".into()));
                        if class_mapping {
                            result.gap_line = Some(result.line);
                        }
                    }
                }
            }
        }
        result.path_argument = has_path;
        if !has_path {
            result.paths.push(String::new());
        }
        return Some(result);
    }
    None
}

// After a top-level property Kotlin can parse stacked class annotations as
// a separate expression. Only accept an adjacent, parenthesized mapping.
fn detached_name<'s>(annotation: Node<'_>, source: &'s str) -> &'s str {
    annotation_name(annotation, source)
        .unwrap_or(&source[annotation.byte_range()])
        .trim_start_matches('@')
}

fn detached_prefix(node: Node<'_>, source: &str, file: &mut LangFileFacts) -> Option<Mapping> {
    if node.kind() != "class_declaration" {
        return None;
    }
    let mut feign = false;
    let mut request = None;
    let mut expr = node.prev_named_sibling()?;
    while expr.kind() == "annotated_expression" {
        let annotation = children(expr).next()?;
        let value = children(expr).nth(1)?;
        let name = detached_name(annotation, source);
        feign |= feign_annotation(name);
        if name == "RequestMapping" && value.kind() == "parenthesized_expression" {
            request = Some((annotation, value));
        }
        expr = value;
    }
    let (annotation, value) = request?;
    if feign && interface(node, source) {
        return None;
    }
    let line = annotation.start_position().row + 1;
    let mut prefix = Mapping {
        line,
        path_argument: true,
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
        prefix.gap_line = Some(line);
    }
    Some(prefix)
}
