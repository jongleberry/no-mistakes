//! C# and Swift complexity projections from one syntax walk.
mod generated;
use crate::model::{
    callable_fingerprint, disambiguate_duplicate_names, AnonymousNamer, FunctionComplexity,
};
use no_mistakes_rule_kernel::syntax::{has_syntax_error, SWIFT_PARSE_FAILURE};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub struct Projections {
    /// First executable body lines keyed by FunctionComplexity::body_key.
    pub body_starts: std::collections::BTreeMap<String, u32>,
    pub standard: Vec<FunctionComplexity>,
    pub optional_chaining: Vec<FunctionComplexity>,
}

pub fn collect(source: &str, file: &str) -> Result<Projections, String> {
    let language = if file.ends_with(".cs") {
        tree_sitter_c_sharp::LANGUAGE
    } else {
        tree_sitter_swift::LANGUAGE
    };
    let mut parser = Parser::new();
    parser
        .set_language(&language.into())
        .map_err(|e| format!("failed to parse source: {e}"))?;
    let tree = parser
        .parse(source, None)
        .ok_or("failed to parse source: parser stopped")?;
    let root = tree.root_node();
    if file.ends_with(".cs") && generated::is_generated_csharp(root, source) {
        return Ok(Projections::default());
    }
    if has_syntax_error(root) {
        return Err(if file.ends_with(".cs") {
            "failed to parse source: syntax error".into()
        } else {
            SWIFT_PARSE_FAILURE.into()
        });
    }
    let mut scope = Vec::new();
    let mut names = AnonymousNamer::default();
    let mut functions: Vec<(FunctionComplexity, (_, u32))> = Vec::new();
    // Restore lexical scope and decision ownership on leaving each subtree.
    let mut pending = vec![(root, 0, None::<usize>)];
    while let Some((node, depth, mut owner)) = pending.pop() {
        scope.truncate(depth);
        let name = || callable_name(node, source);
        if matches!(
            node.kind(),
            "class_declaration"
                | "struct_declaration"
                | "record_declaration"
                | "interface_declaration"
                | "namespace_declaration"
        ) {
            scope.extend(name());
        } else if callable(node) {
            scope.push(name().unwrap_or_else(|| names.next(&scope, "closure")));
            owner = Some(functions.len());
            functions.push((
                FunctionComplexity {
                    file: file.into(),
                    name: scope.join("::"),
                    start_line: node.start_position().row as u32 + 1,
                    end_line: node.end_position().row as u32 + 1,
                    complexity: 1,
                },
                (&source[node.byte_range()], 0),
            ));
        } else if let Some(index) = owner {
            let (function, (_, optional)) = &mut functions[index];
            function.complexity += u32::from(decision(node));
            if node.kind() == "conditional_access_expression"
                || (node.kind() == "?"
                    && node
                        .parent()
                        .is_some_and(|p| p.kind() == "navigation_expression"))
            {
                *optional += 1;
            }
        }
        let start = pending.len();
        let mut cursor = node.walk();
        pending.extend(
            node.children(&mut cursor)
                .map(|child| (child, scope.len(), owner)),
        );
        pending[start..].reverse();
    }
    disambiguate_duplicate_names(&mut functions, |(text, _)| callable_fingerprint(text));
    let mut result = Projections::default();
    for (mut function, (_, optional)) in functions {
        result.standard.push(function.clone());
        function.complexity += optional;
        result.optional_chaining.push(function);
    }
    Ok(result)
}

fn callable_name(node: Node<'_>, source: &str) -> Option<String> {
    let text = |field| {
        node.child_by_field_name(field)
            .map(|n| source[n.byte_range()].to_owned())
    };
    match node.kind() {
        "operator_declaration" => text("operator").map(|operator| format!("operator{operator}")),
        "conversion_operator_declaration" => {
            text("type").map(|target| format!("operator {target}"))
        }
        "destructor_declaration" => text("name").map(|name| format!("~{name}")),
        _ => text("name"),
    }
}

fn callable(node: Node<'_>) -> bool {
    match node.kind() {
        "lambda_expression" | "anonymous_method_expression" | "lambda_literal" => true,
        "method_declaration"
        | "constructor_declaration"
        | "operator_declaration"
        | "conversion_operator_declaration"
        | "destructor_declaration"
        | "local_function_statement"
        | "function_declaration"
        | "init_declaration"
        | "deinit_declaration" => node.child_by_field_name("body").is_some(),
        _ => false,
    }
}

fn decision(node: Node<'_>) -> bool {
    match node.kind() {
        "if_statement"
        | "guard_statement"
        | "while_statement"
        | "repeat_while_statement"
        | "for_statement"
        | "foreach_statement"
        | "catch_clause"
        | "catch_block"
        | "conditional_expression"
        | "ternary_expression"
        | "&&"
        | "||"
        | "??"
        | "??="
        | "when_clause" => true,
        // Swift do blocks and pattern matching in if case add no extra branch.
        "do_statement" => node.child_by_field_name("condition").is_some(),
        "case" => node
            .parent()
            .is_some_and(|p| matches!(p.kind(), "switch_section" | "switch_entry")),
        "switch_expression_arm" => !node.child(0).is_some_and(|n| n.kind() == "discard"),
        _ => false,
    }
}

/// Assign stable identities to overloaded callables collected from a prepared tree.
pub fn standard(mut functions: Vec<(FunctionComplexity, &str)>) -> Projections {
    // Appending a closure must not rename the first one and invalidate its baseline.
    let mut ordinals = std::collections::BTreeMap::new();
    for (function, _) in &mut functions {
        if function.name.ends_with("<closure>") || function.name.ends_with("<lambda>") {
            let index = ordinals.entry(function.name.clone()).or_insert(0usize);
            *index += 1;
            if *index > 1 {
                function.name.push_str(&format!("#{index}"));
            }
        }
    }
    disambiguate_duplicate_names(&mut functions, |text| callable_fingerprint(text));
    let standard = functions
        .into_iter()
        .map(|(function, _)| function)
        .collect::<Vec<_>>();
    Projections {
        body_starts: Default::default(),
        optional_chaining: standard.clone(),
        standard,
    }
}
