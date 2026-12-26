use super::super::shared;
use oxc_ast::ast::{Expression, ObjectPropertyKind, Program};
use oxc_ast::AstKind;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn mutated_root_bindings(
    program: &Program<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> (BTreeSet<String>, BTreeMap<String, BTreeSet<String>>) {
    if bindings.is_empty() {
        return (BTreeSet::new(), BTreeMap::new());
    }
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program);
    let (scoping, nodes) = (built.semantic.scoping(), built.semantic.nodes());
    let (mut mutated, mut specs) = (BTreeSet::new(), BTreeMap::new());
    for (name, init) in bindings {
        let Some(symbol) = scoping.get_root_binding(name.as_str().into()) else {
            continue;
        };
        if !scoping.symbol_is_mutated(symbol) {
            continue;
        }
        mutated.insert(name.clone());
        let mut found = BTreeSet::new();
        collect_literal_specifiers(init, source, &mut found);
        for reference in scoping
            .get_resolved_references(symbol)
            .filter(|r| r.is_write())
        {
            if let AstKind::AssignmentExpression(assign) =
                nodes.kind(nodes.parent_id(reference.node_id()))
            {
                collect_literal_specifiers(&assign.right, source, &mut found);
            }
        }
        if !found.is_empty() {
            specs.insert(name.clone(), found);
        }
    }
    (mutated, specs)
}

fn collect_literal_specifiers(expr: &Expression<'_>, source: &str, out: &mut BTreeSet<String>) {
    let expr = expr.get_inner_expression();
    if let Some(s) = shared::optional_string(expr, source) {
        out.insert(s);
    } else if let Expression::ConditionalExpression(cond) = expr {
        collect_literal_specifiers(&cond.consequent, source, out);
        collect_literal_specifiers(&cond.alternate, source, out);
    } else if let Expression::LogicalExpression(logic) = expr {
        collect_literal_specifiers(&logic.left, source, out);
        collect_literal_specifiers(&logic.right, source, out);
    } else if let Expression::ArrayExpression(arr) = expr {
        for item in &arr.elements {
            if let Some(e) = item.as_expression() {
                collect_literal_specifiers(e, source, out);
            }
        }
    } else if let Expression::ObjectExpression(obj) = expr {
        for prop in &obj.properties {
            if let ObjectPropertyKind::ObjectProperty(p) = prop {
                if matches!(
                    shared::property_key_name(&p.key).as_deref(),
                    Some("globalSetup" | "globalTeardown")
                ) {
                    collect_literal_specifiers(&p.value, source, out);
                }
            }
        }
    }
}
