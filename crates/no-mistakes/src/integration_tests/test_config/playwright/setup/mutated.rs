use super::super::shared;
use oxc_ast::ast::{
    ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind, Program,
};
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolId};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct MutatedBindings<'a> {
    semantic: Option<Semantic<'a>>,
    pub(super) mutated: BTreeSet<String>,
    pub(super) conservative: BTreeMap<String, BTreeSet<String>>,
}

impl<'a> MutatedBindings<'a> {
    pub(super) fn collect_object_field_specifiers(
        &self,
        object: &ObjectExpression<'a>,
        field_name: &str,
        bindings: &BTreeMap<String, &'a Expression<'a>>,
        source: &str,
    ) -> BTreeSet<String> {
        let Some(semantic) = self.semantic.as_ref() else {
            return BTreeSet::new();
        };
        let (mut seen, mut out) = (BTreeSet::new(), BTreeSet::new());
        for prop in &object.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(p)
                    if shared::property_key_name(&p.key).as_deref() == Some(field_name) =>
                {
                    collect_literal_specifiers(
                        &p.value, bindings, semantic, source, &mut seen, &mut out,
                    );
                }
                ObjectPropertyKind::SpreadProperty(sp) => {
                    collect_literal_specifiers(
                        &sp.argument,
                        bindings,
                        semantic,
                        source,
                        &mut seen,
                        &mut out,
                    );
                }
                _ => {}
            }
        }
        out
    }
}

pub(super) fn analyze<'a>(
    program: &'a Program<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    source: &str,
) -> MutatedBindings<'a> {
    if bindings.is_empty() {
        return MutatedBindings {
            semantic: None,
            mutated: BTreeSet::new(),
            conservative: BTreeMap::new(),
        };
    }
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program);
    let scoping = built.semantic.scoping();
    let (mut mutated, mut conservative) = (BTreeSet::new(), BTreeMap::new());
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
            conservative.insert(name.clone(), found);
        }
    }
    MutatedBindings {
        semantic: Some(built.semantic),
        mutated,
        conservative,
    }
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
            match item {
                ArrayExpressionElement::SpreadElement(sp) => {
                    collect_literal_specifiers(&sp.argument, bindings, semantic, source, seen, out);
                }
                other => {
                    if let Some(e) = other.as_expression() {
                        collect_literal_specifiers(e, bindings, semantic, source, seen, out);
                    }
                }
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
