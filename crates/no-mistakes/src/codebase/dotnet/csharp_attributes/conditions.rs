use super::Import;
use crate::codebase::dotnet::DotnetProjectFacts;
use tree_sitter::Node;

pub(super) fn guards(mut node: Node<'_>, source: &str) -> Vec<(String, bool)> {
    let mut guards = Vec::new();
    while let Some(parent) = node.parent() {
        if matches!(parent.kind(), "preproc_if" | "preproc_elif") {
            if let Some(test) = parent.child_by_field_name("condition") {
                let mut positive = parent.child_by_field_name("alternative") != Some(node);
                let mut test = test;
                while matches!(test.kind(), "unary_expression" | "parenthesized_expression") {
                    positive ^= test.kind() == "unary_expression";
                    let Some(inner) = test.named_child(0) else {
                        break;
                    };
                    test = inner;
                }
                let name = match test.kind() {
                    "identifier" | "boolean_literal" => &source[test.byte_range()],
                    _ => "",
                };
                guards.push((name.to_owned(), positive));
            }
        }
        node = parent;
    }
    guards
}

pub(super) fn active(
    import: &Import,
    owner: Option<&DotnetProjectFacts>,
    path: &std::path::Path,
) -> Option<Import> {
    let mut import = import.clone();
    import.speculative = owner.is_some_and(|project| project.speculative_files.contains(path));
    for (expression, positive) in &import.conditions {
        let known = match expression.as_str() {
            "true" => Some(true),
            "false" => Some(false),
            "" => None,
            // Build targets can add symbols after MSBuild evaluation.
            name => owner
                .and_then(|p| p.defines.as_ref())
                .and_then(|symbols| symbols.contains(name).then_some(true)),
        };
        match known {
            Some(value) if value != *positive => return None,
            None => import.speculative = true,
            _ => {}
        }
    }
    Some(import)
}
