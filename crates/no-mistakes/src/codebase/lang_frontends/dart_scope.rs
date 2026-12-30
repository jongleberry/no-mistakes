use super::super::directives::child;
use super::{Directive, LangFactMap};
use std::path::Path;
use tree_sitter::Node;

pub(super) fn resolve_directives(
    facts: &mut LangFactMap,
    importer: &Path,
    directives: Vec<Directive>,
) -> Vec<Directive> {
    let package = facts.files[importer].package.as_ref();
    let mut resolved = Vec::new();
    let mut unresolved = Vec::new();
    for mut directive in directives {
        if let Some(path) = &directive.target {
            if facts.files.contains_key(path) {
                resolved.push(directive);
            } else {
                unresolved.push(path.clone());
            }
            continue;
        }
        let Some(files) = facts.files_by_module.get(&directive.uri) else {
            continue;
        };
        let own = |path: &Path| package.is_some() && facts.files[path].package.as_ref() == package;
        let local = files.iter().any(|path| own(path));
        let mut matches = files.iter().filter(|path| !local || own(path));
        let Some(first) = matches.next() else {
            continue;
        };
        for path in matches {
            directive.target = Some(path.clone());
            resolved.push(directive.clone());
        }
        directive.target = Some(first.clone());
        resolved.push(directive);
    }
    if !unresolved.is_empty() {
        facts
            .unresolved_loads
            .entry(importer.to_path_buf())
            .or_default()
            .extend(unresolved);
    }
    resolved
}

pub(super) fn type_parameter(node: Node<'_>, name: &str, source: &str) -> bool {
    std::iter::successors(node.parent(), Node::parent).any(|ancestor| {
        // Dart puts a function body beside its signature, including for methods.
        let scope = match ancestor.kind() {
            "function_body" => {
                let Some(signature) =
                    std::iter::successors(ancestor.prev_named_sibling(), Node::prev_named_sibling)
                        .find(|n| !n.is_extra())
                else {
                    return false;
                };
                child(signature, "function_signature").unwrap_or(signature)
            }
            "program" | "class_body" | "block" => return false,
            _ => ancestor,
        };
        let Some(parameters) = child(scope, "type_parameters") else {
            return false;
        };
        let mut cursor = parameters.walk();
        let mut params = parameters.named_children(&mut cursor);
        params.any(|parameter| {
            parameter
                .child_by_field_name("name")
                .is_some_and(|id| &source[id.byte_range()] == name)
        })
    })
}
