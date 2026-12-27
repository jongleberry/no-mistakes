mod java;
mod kotlin;
mod php;
mod ruby;
use super::{native, FunctionComplexity, Path, SourceStore};
use tree_sitter::Node;

enum Event {
    Skip,
    Enter(String),
    Namespace(String),
    Callable(String),
    Decision,
    Other,
}

pub(super) fn collect(
    sources: &SourceStore,
    path: &Path,
    source: &str,
    file: &str,
) -> Result<native::Projections, String> {
    let tree = sources
        .queue_tree(path, source)
        .ok_or("failed to parse source: parser stopped")?;
    let root = tree.root_node();
    if generated(root, source) {
        return Ok(native::Projections::default());
    }
    if root.has_error()
        && !(matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("kt" | "kts")
        ) && kotlin::only_missing_final_separator(root))
    {
        return Err("failed to parse source: syntax error".into());
    }
    let extension = path.extension().and_then(|ext| ext.to_str());
    let event = match extension {
        Some("php") => php::event,
        Some("rb") => ruby::event,
        Some("java") => java::event,
        Some("kt" | "kts") => kotlin::event,
        _ => event,
    };
    let mut scope = Vec::<String>::new();
    let mut namespace = String::new();
    let mut bodies = Vec::new();
    let mut functions = Vec::<(FunctionComplexity, &str)>::new();
    let mut pending = vec![(root, 0, None::<usize>)];
    while let Some((node, depth, mut owner)) = pending.pop() {
        scope.truncate(depth);
        let excluded = match node.kind() {
            "singleton_method" => {
                let receiver = node.child_by_field_name("object");
                if let Some(object) = receiver {
                    pending.push((object, depth, owner));
                }
                receiver
            }
            "property_promotion_parameter" => node.child_by_field_name("default_value"),
            _ => None,
        };
        match event(node, source) {
            Event::Skip => continue,
            Event::Namespace(prefix) => namespace = prefix,
            Event::Enter(name) => {
                scope.push(name);
                // Ruby class bodies and superclass expressions execute immediately.
                if !file.ends_with(".rb") {
                    owner = None;
                }
            }
            Event::Callable(name) => {
                scope.push(name);
                owner = Some(functions.len());
                let body = match extension {
                    Some("rb") => ruby::body(node),
                    Some("php") => php::body(node),
                    _ => None,
                };
                if let Some(body) = body {
                    bodies.push((functions.len(), body.start_position().row as u32 + 1));
                }
                functions.push((
                    FunctionComplexity {
                        file: file.into(),
                        name: format!("{namespace}{}", scope.join("::")),
                        complexity: 1,
                        start_line: node.start_position().row as u32 + 1,
                        end_line: node.end_position().row as u32 + 1,
                    },
                    &source[node.byte_range()],
                ));
            }
            Event::Decision => {
                if let Some(i) = owner {
                    functions[i].0.complexity += 1;
                }
            }
            Event::Other => {}
        }
        let offset = pending.len();
        let mut cursor = node.walk();
        pending.extend(
            node.children(&mut cursor)
                .filter(|child| Some(*child) != excluded)
                .map(|child| (child, scope.len(), owner)),
        );
        pending[offset..].reverse();
    }
    let mut projection = native::standard(functions);
    for (index, line) in bodies {
        projection
            .body_starts
            .insert(projection.standard[index].body_key().into_owned(), line);
    }
    Ok(projection)
}

fn generated(root: Node<'_>, source: &str) -> bool {
    let mut cursor = root.walk();
    for node in root.named_children(&mut cursor) {
        if node.kind() == "php_tag" {
            continue;
        }
        if !matches!(
            node.kind(),
            "comment" | "line_comment" | "multiline_comment" | "block_comment"
        ) {
            break;
        }
        let line = source[node.byte_range()].trim_end_matches('\r');
        if node.start_position().column == 0
            && (line.starts_with("// Code generated ") || line.starts_with("# Code generated "))
            && line.ends_with(" DO NOT EDIT.")
        {
            return true;
        }
    }
    false
}

fn field<'a>(node: Node<'_>, source: &'a str, key: &str) -> Option<&'a str> {
    node.child_by_field_name(key)
        .map(|n| &source[n.byte_range()])
}

fn event(node: Node<'_>, source: &str) -> Event {
    match node.kind() {
        "function_declaration" | "method_declaration"
            if node.child_by_field_name("body").is_some() =>
        {
            let name = field(node, source, "name").unwrap_or_default();
            let receiver = node
                .child_by_field_name("receiver")
                .and_then(|r| r.named_child(0))
                .and_then(|r| field(r, source, "type"));
            Event::Callable(receiver.map_or_else(
                || name.into(),
                |ty| format!("{}::{name}", ty.trim_start_matches('*')),
            ))
        }
        "func_literal" => Event::Callable("<closure>".into()),
        "if_statement" | "for_statement" | "expression_case" | "type_case"
        | "communication_case" | "&&" | "||" => Event::Decision,
        _ => Event::Other,
    }
}
