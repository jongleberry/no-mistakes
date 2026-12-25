use super::Syntax;
use crate::test_flow::{containers, BindingTarget, ContainerReferences, Trial};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentPattern, AssignmentTargetPropertyIdentifier,
    AssignmentTargetPropertyProperty, AssignmentTargetWithDefault, BindingIdentifier,
    BindingPattern, BindingProperty, CallExpression, ComputedMemberExpression, Expression,
    ForStatementLeft, IdentifierReference, StaticMemberExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{ReferenceId, Semantic, SymbolId};

pub(super) fn collect_for_of_symbols(
    left: &ForStatementLeft<'_>,
    semantic: &Semantic<'_>,
) -> Option<BindingTarget> {
    let mut collector = SymbolCollector {
        semantic,
        symbols: Vec::new(),
    };
    collector.visit_for_statement_left(left);
    (!collector.symbols.is_empty()).then_some(BindingTarget::Array(
        collector.symbols.into_iter().map(Some).collect(),
    ))
}

pub(super) fn collect_for_of_defaults(
    syntax: &Syntax<'_, '_>,
    left: &ForStatementLeft<'_>,
    header: &mut ContainerReferences,
) {
    DefaultCollector { syntax, header }.visit_for_statement_left(left);
}

pub(super) fn callback_navigates_own_param(expr: &Expression<'_>, semantic: &Semantic<'_>) -> bool {
    let (params, arrow_body, fn_body) = match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => (&arrow.params, Some(&arrow.body), None),
        Expression::FunctionExpression(func) => (&func.params, None, func.body.as_ref()),
        _ => return false,
    };
    let mut collector = SymbolCollector {
        semantic,
        symbols: Vec::new(),
    };
    collector.visit_formal_parameters(params);
    if collector.symbols.is_empty() {
        return false;
    }
    let mut finder = NavFinder {
        semantic,
        tracked: collector.symbols.into_iter().collect(),
        found: false,
    };
    match (arrow_body, fn_body) {
        (Some(ArrowFunctionBody::FunctionBody(body)), _) | (_, Some(body)) => {
            finder.visit_function_body(body);
        }
        (Some(other), _) => {
            if let Some(expr) = other.as_expression() {
                finder.visit_expression(expr);
            }
        }
        _ => {}
    }
    finder.found
}

struct SymbolCollector<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    symbols: Vec<SymbolId>,
}

impl SymbolCollector<'_, '_> {
    fn push_ref(&mut self, ref_id: Option<ReferenceId>) {
        if let Some(sym) =
            ref_id.and_then(|id| self.semantic.scoping().get_reference(id).symbol_id())
        {
            self.symbols.push(sym);
        }
    }
}

impl<'ast> Visit<'ast> for SymbolCollector<'_, 'ast> {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'ast>) {
        self.symbols.extend(id.symbol_id.get());
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        self.push_ref(id.reference_id.get());
    }

    fn visit_assignment_pattern(&mut self, pattern: &AssignmentPattern<'ast>) {
        self.visit_binding_pattern(&pattern.left);
    }

    fn visit_assignment_target_with_default(&mut self, target: &AssignmentTargetWithDefault<'ast>) {
        self.visit_assignment_target(&target.binding);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        prop: &AssignmentTargetPropertyIdentifier<'ast>,
    ) {
        self.push_ref(prop.binding.reference_id.get());
    }

    fn visit_assignment_target_property_property(
        &mut self,
        prop: &AssignmentTargetPropertyProperty<'ast>,
    ) {
        self.visit_assignment_target_maybe_default(&prop.binding);
    }

    fn visit_binding_property(&mut self, prop: &BindingProperty<'ast>) {
        self.visit_binding_pattern(&prop.value);
    }

    fn visit_static_member_expression(&mut self, _: &StaticMemberExpression<'ast>) {}

    fn visit_computed_member_expression(&mut self, _: &ComputedMemberExpression<'ast>) {}
}

struct DefaultCollector<'a, 'b, 'ast> {
    syntax: &'a Syntax<'b, 'ast>,
    header: &'a mut ContainerReferences,
}

impl<'ast> Visit<'ast> for DefaultCollector<'_, '_, 'ast> {
    fn visit_assignment_pattern(&mut self, pattern: &AssignmentPattern<'ast>) {
        self.header
            .extend(containers::collect(self.syntax, &pattern.right, Trial::Absent).references);
        self.visit_binding_pattern(&pattern.left);
    }

    fn visit_assignment_target_with_default(&mut self, target: &AssignmentTargetWithDefault<'ast>) {
        self.header
            .extend(containers::collect(self.syntax, &target.init, Trial::Absent).references);
        self.visit_assignment_target(&target.binding);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        prop: &AssignmentTargetPropertyIdentifier<'ast>,
    ) {
        if let Some(init) = &prop.init {
            self.header
                .extend(containers::collect(self.syntax, init, Trial::Absent).references);
        }
    }
}

struct NavFinder<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    tracked: FxHashSet<SymbolId>,
    found: bool,
}

impl NavFinder<'_, '_> {
    fn expr_symbol(&self, expr: &Expression<'_>) -> Option<SymbolId> {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return None;
        };
        self.semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }
}

impl<'ast> Visit<'ast> for NavFinder<'_, 'ast> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'ast>) {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) {
            if let (Some(sym), Some(src)) = (id.symbol_id.get(), self.expr_symbol(init)) {
                if self.tracked.contains(&src) {
                    self.tracked.insert(sym);
                }
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() {
            if matches!(member.property.name.as_str(), "goto" | "reload") {
                if let Some(sym) = self.expr_symbol(&member.object) {
                    self.found |= self.tracked.contains(&sym);
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}
