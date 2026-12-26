use super::super::shared;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, IdentifierReference, ObjectExpression,
    ObjectPropertyKind, Program,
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
        let mut collector = Collector::new(bindings, semantic, source, BTreeSet::new());
        collector.object(object, Some(field_name));
        collector.out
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
        let mut collector = Collector::new(
            bindings,
            &built.semantic,
            source,
            BTreeSet::from([name.clone()]),
        );
        collector.expr(init);
        collector.writes(symbol);
        if !collector.out.is_empty() {
            conservative.insert(name.clone(), collector.out);
        }
    }
    MutatedBindings {
        semantic: Some(built.semantic),
        mutated,
        conservative,
    }
}

struct Collector<'a, 'b> {
    bindings: &'b BTreeMap<String, &'a Expression<'a>>,
    semantic: &'b Semantic<'a>,
    source: &'b str,
    seen: BTreeSet<String>,
    out: BTreeSet<String>,
}

impl<'a, 'b> Collector<'a, 'b> {
    fn new(
        bindings: &'b BTreeMap<String, &'a Expression<'a>>,
        semantic: &'b Semantic<'a>,
        source: &'b str,
        seen: BTreeSet<String>,
    ) -> Self {
        Self {
            bindings,
            semantic,
            source,
            seen,
            out: BTreeSet::new(),
        }
    }

    fn expr(&mut self, expr: &Expression<'a>) {
        let expr = expr.get_inner_expression();
        if let Some(s) = shared::optional_string(expr, self.source) {
            self.out.insert(s);
            return;
        }
        match expr {
            Expression::Identifier(id) => self.identifier(id),
            Expression::ConditionalExpression(cond) => {
                self.expr(&cond.consequent);
                self.expr(&cond.alternate);
            }
            Expression::LogicalExpression(logic) => {
                self.expr(&logic.left);
                self.expr(&logic.right);
            }
            Expression::ArrayExpression(arr) => self.array(arr),
            Expression::ObjectExpression(obj) => self.object(obj, None),
            _ => {}
        }
    }

    fn identifier(&mut self, id: &IdentifierReference<'a>) {
        let scoping = self.semantic.scoping();
        let Some(root_sym) = scoping.get_root_binding(id.name.as_str().into()) else {
            return;
        };
        if scoping.get_reference(id.reference_id()).symbol_id() != Some(root_sym)
            || !self.seen.insert(id.name.to_string())
        {
            return;
        }
        if let Some(init) = self.bindings.get(id.name.as_str()) {
            self.expr(init);
        }
        if scoping.symbol_is_mutated(root_sym) {
            self.writes(root_sym);
        }
    }

    fn array(&mut self, arr: &ArrayExpression<'a>) {
        for item in &arr.elements {
            if let ArrayExpressionElement::SpreadElement(sp) = item {
                self.expr(&sp.argument);
            } else if let Some(e) = item.as_expression() {
                self.expr(e);
            }
        }
    }

    fn object(&mut self, obj: &ObjectExpression<'a>, only_field: Option<&str>) {
        for prop in &obj.properties {
            match prop {
                ObjectPropertyKind::ObjectProperty(p)
                    if match only_field {
                        Some(field) => shared::property_key_name(&p.key).as_deref() == Some(field),
                        None => matches!(
                            shared::property_key_name(&p.key).as_deref(),
                            Some("globalSetup" | "globalTeardown")
                        ),
                    } =>
                {
                    self.expr(&p.value);
                }
                ObjectPropertyKind::SpreadProperty(sp) => self.expr(&sp.argument),
                _ => {}
            }
        }
    }

    fn writes(&mut self, symbol: SymbolId) {
        let (scoping, nodes) = (self.semantic.scoping(), self.semantic.nodes());
        for reference in scoping
            .get_resolved_references(symbol)
            .filter(|r| r.is_write())
        {
            if let AstKind::AssignmentExpression(assign) =
                nodes.kind(nodes.parent_id(reference.node_id()))
            {
                self.expr(&assign.right);
            }
        }
    }
}
