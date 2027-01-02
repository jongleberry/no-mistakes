use super::shared;
use oxc_ast::ast::{
    ArrowFunctionExpression, Expression, Function, FunctionBody, IdentifierReference,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::BTreeSet;

pub(super) fn hoisted_vars(body: &FunctionBody<'_>) -> BTreeSet<String> {
    let mut hoisted = BTreeSet::new();
    HoistedVars(&mut hoisted).visit_function_body(body);
    hoisted
}

pub(super) fn uses_shadowed(expr: &Expression<'_>, shadowed: &BTreeSet<String>) -> bool {
    if shadowed.is_empty() {
        return false;
    }
    let mut visitor = UsesShadowed(shadowed, false);
    visitor.visit_expression(expr);
    visitor.1
}

struct HoistedVars<'s>(&'s mut BTreeSet<String>);
impl<'a> Visit<'a> for HoistedVars<'_> {
    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind == VariableDeclarationKind::Var {
            for declarator in &decl.declarations {
                self.0.extend(shared::binding_pattern_names(&declarator.id));
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
}

struct UsesShadowed<'s>(&'s BTreeSet<String>, bool);
impl<'a> Visit<'a> for UsesShadowed<'_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if self.0.contains(id.name.as_str()) {
            self.1 = true;
        }
    }
}
