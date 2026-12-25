use crate::test_flow::syntax::fixture;
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    Argument, AssignmentExpression, AssignmentTarget, Expression, FormalParameters,
    IdentifierReference, Program, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};

/// Symbols assigned `new ...` with a Playwright `page`/`context` fixture (or another hook object)
/// in a file, for example page objects created in `beforeEach`.
pub(super) fn collect_hook_objects<'ast>(
    program: &'ast Program<'ast>,
    semantic: &Semantic<'ast>,
) -> FxHashSet<SymbolId> {
    let mut visitor = HookObjects {
        semantic,
        fixture_symbols: FxHashSet::default(),
        objects: FxHashSet::default(),
    };
    visitor.visit_program(program);
    visitor.objects
}

struct HookObjects<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    fixture_symbols: FxHashSet<SymbolId>,
    objects: FxHashSet<SymbolId>,
}

impl<'ast> HookObjects<'_, 'ast> {
    fn symbol_of(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        id.reference_id
            .get()
            .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
    }

    fn references_tracked_arg(&self, arguments: &[Argument<'ast>]) -> bool {
        let mut finder = FixtureArg {
            semantic: self.semantic,
            fixtures: &self.fixture_symbols,
            objects: &self.objects,
            found: false,
        };
        for arg in arguments {
            finder.visit_argument(arg);
            if finder.found {
                return true;
            }
        }
        false
    }
}

impl<'ast> Visit<'ast> for HookObjects<'_, 'ast> {
    fn visit_formal_parameters(&mut self, params: &FormalParameters<'ast>) {
        let first = params.items.first().map(|item| &item.pattern);
        for name in ["page", "context"] {
            if let Some(symbol) = fixture(first, name) {
                self.fixture_symbols.insert(symbol);
            }
        }
        walk::walk_formal_parameters(self, params);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'ast>) {
        if let (oxc_ast::ast::BindingPattern::BindingIdentifier(id), Some(init)) =
            (&declarator.id, declarator.init.as_ref())
        {
            if let Some(symbol) = id.symbol_id.get() {
                let mut finder = FixtureArg {
                    semantic: self.semantic,
                    fixtures: &self.fixture_symbols,
                    objects: &self.objects,
                    found: false,
                };
                finder.visit_expression(init);
                if finder.found {
                    self.fixture_symbols.insert(symbol);
                }
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'ast>) {
        let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left else {
            walk::walk_assignment_expression(self, assign);
            return;
        };
        let mut right = assign.right.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = right {
            right = awaited.argument.get_inner_expression();
        }
        if let Expression::NewExpression(new_expr) = right {
            if self.references_tracked_arg(&new_expr.arguments) {
                if let Some(symbol) = self.symbol_of(id) {
                    self.objects.insert(symbol);
                }
            }
        }
        walk::walk_assignment_expression(self, assign);
    }
}

struct FixtureArg<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    fixtures: &'a FxHashSet<SymbolId>,
    objects: &'a FxHashSet<SymbolId>,
    found: bool,
}

impl<'ast> Visit<'ast> for FixtureArg<'_, 'ast> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'ast>) {
        if self.found {
            return;
        }
        if let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
        {
            if self.fixtures.contains(&symbol) || self.objects.contains(&symbol) {
                self.found = true;
            }
        }
    }
}
