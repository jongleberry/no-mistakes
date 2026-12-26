use super::super::shared;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind, Program};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};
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
    let scoping = built.semantic.scoping();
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
        let mut seen = BTreeSet::from([name.clone()]);
        collect_literal_specifiers(
            init,
            bindings,
            &built.semantic,
            source,
            &mut seen,
            &mut found,
        );
        collect_writes(
            symbol,
            bindings,
            &built.semantic,
            source,
            &mut seen,
            &mut found,
        );
        if !found.is_empty() {
            specs.insert(name.clone(), found);
        }
    }
    (mutated, specs)
}

fn collect_writes(
    symbol: SymbolId,
    bindings: &BTreeMap<String, &Expression<'_>>,
    semantic: &Semantic<'_>,
    source: &str,
    seen: &mut BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    let (scoping, nodes) = (semantic.scoping(), semantic.nodes());
    for reference in scoping
        .get_resolved_references(symbol)
        .filter(|r| r.is_write())
    {
        if let AstKind::AssignmentExpression(assign) =
            nodes.kind(nodes.parent_id(reference.node_id()))
        {
            collect_literal_specifiers(&assign.right, bindings, semantic, source, seen, out);
        }
    }
}

fn collect_literal_specifiers(
    expr: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    semantic: &Semantic<'_>,
    source: &str,
    seen: &mut BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    let expr = expr.get_inner_expression();
    if let Some(s) = shared::optional_string(expr, source) {
        out.insert(s);
    } else if let Expression::Identifier(id) = expr {
        let scoping = semantic.scoping();
        let Some(root_sym) = scoping.get_root_binding(id.name.as_str().into()) else {
            return;
        };
        if scoping.get_reference(id.reference_id()).symbol_id() == Some(root_sym)
            && seen.insert(id.name.to_string())
        {
            if let Some(init) = bindings.get(id.name.as_str()) {
                collect_literal_specifiers(init, bindings, semantic, source, seen, out);
            }
            if scoping.symbol_is_mutated(root_sym) {
                collect_writes(root_sym, bindings, semantic, source, seen, out);
            }
        }
    } else if let Expression::ConditionalExpression(cond) = expr {
        collect_literal_specifiers(&cond.consequent, bindings, semantic, source, seen, out);
        collect_literal_specifiers(&cond.alternate, bindings, semantic, source, seen, out);
    } else if let Expression::LogicalExpression(logic) = expr {
        collect_literal_specifiers(&logic.left, bindings, semantic, source, seen, out);
        collect_literal_specifiers(&logic.right, bindings, semantic, source, seen, out);
    } else if let Expression::ArrayExpression(arr) = expr {
        for item in &arr.elements {
            if let ArrayExpressionElement::SpreadElement(sp) = item {
                collect_literal_specifiers(&sp.argument, bindings, semantic, source, seen, out);
            } else if let Some(e) = item.as_expression() {
                collect_literal_specifiers(e, bindings, semantic, source, seen, out);
            }
        }
    } else if let Expression::ObjectExpression(obj) = expr {
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(p)
                    if matches!(
                        shared::property_key_name(&p.key).as_deref(),
                        Some("globalSetup" | "globalTeardown")
                    ) =>
                {
                    collect_literal_specifiers(&p.value, bindings, semantic, source, seen, out);
                }
                ObjectPropertyKind::SpreadProperty(sp) => {
                    collect_literal_specifiers(&sp.argument, bindings, semantic, source, seen, out);
                }
                _ => {}
            }
        }
    }
}
