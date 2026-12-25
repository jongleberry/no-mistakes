use super::Syntax;
use crate::test_flow::{containers, BindingTarget, ContainerReferences, Trial};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    AssignmentPattern, AssignmentTargetPropertyIdentifier, AssignmentTargetPropertyProperty,
    AssignmentTargetWithDefault, BindingIdentifier, BindingPattern, BindingProperty,
    ComputedMemberExpression, ForOfStatement, ForStatementLeft, FormalParameters,
    IdentifierReference, Program, StaticMemberExpression,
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

pub(in crate::test_flow) fn collect_all_for_of_symbols(
    program: &Program<'_>,
    semantic: &Semantic<'_>,
) -> FxHashSet<SymbolId> {
    let mut collector = ForOfCollector {
        semantic,
        symbols: FxHashSet::default(),
    };
    collector.visit_program(program);
    collector.symbols
}

pub(super) fn collect_param_symbols(
    params: &FormalParameters<'_>,
    semantic: &Semantic<'_>,
) -> Vec<SymbolId> {
    let mut collector = SymbolCollector {
        semantic,
        symbols: Vec::new(),
    };
    collector.visit_formal_parameters(params);
    collector.symbols
}

pub(super) fn collect_binding_symbols(
    pattern: &BindingPattern<'_>,
    semantic: &Semantic<'_>,
) -> Vec<SymbolId> {
    let mut collector = SymbolCollector {
        semantic,
        symbols: Vec::new(),
    };
    collector.visit_binding_pattern(pattern);
    collector.symbols
}

pub(super) fn collect_assignment_symbols(
    target: &oxc_ast::ast::AssignmentTarget<'_>,
    semantic: &Semantic<'_>,
) -> Vec<SymbolId> {
    let mut collector = SymbolCollector {
        semantic,
        symbols: Vec::new(),
    };
    collector.visit_assignment_target(target);
    collector.symbols
}

pub(super) fn collect_for_of_head_symbols(
    left: &ForStatementLeft<'_>,
    semantic: &Semantic<'_>,
) -> Vec<SymbolId> {
    let mut collector = SymbolCollector {
        semantic,
        symbols: Vec::new(),
    };
    collector.visit_for_statement_left(left);
    collector.symbols
}

pub(super) fn collect_for_of_defaults(
    syntax: &Syntax<'_, '_>,
    left: &ForStatementLeft<'_>,
    header: &mut ContainerReferences,
) {
    DefaultCollector { syntax, header }.visit_for_statement_left(left);
}

struct ForOfCollector<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    symbols: FxHashSet<SymbolId>,
}

impl<'ast> Visit<'ast> for ForOfCollector<'_, 'ast> {
    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'ast>) {
        if stmt.r#await || !super::record::is_plain_literal_array(&stmt.right) {
            let mut collector = SymbolCollector {
                semantic: self.semantic,
                symbols: Vec::new(),
            };
            collector.visit_for_statement_left(&stmt.left);
            self.symbols.extend(collector.symbols);
        }
        walk::walk_for_of_statement(self, stmt);
    }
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
