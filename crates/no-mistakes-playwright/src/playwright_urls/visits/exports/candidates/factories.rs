use super::{count_visits, Navigation};
use oxc_ast::{
    ast::{Expression, Function, Program, VariableDeclarator},
    AstKind,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{ScopeFlags, Semantic};
use std::collections::HashSet;

pub(super) fn callee<'a>(
    binding: &'a VariableDeclarator<'a>,
    program: &Program<'a>,
    factories: &mut Option<HashSet<&'a str>>,
) -> Option<&'a Expression<'a>> {
    let Expression::CallExpression(call) = binding.init.as_ref()?.get_inner_expression() else {
        return None;
    };
    let callee = call.callee.get_inner_expression();
    let Expression::Identifier(id) = callee else {
        return None;
    };
    factories
        .get_or_insert_with(|| names(program))
        .contains(id.name.as_str())
        .then_some(callee)
}

// Walk statements so a hoisted var in a block and a named default export
// are visible too. Only semantic resolution can confirm the actual binding.
fn names<'a>(program: &Program<'a>) -> HashSet<&'a str> {
    let mut factories = Factories(HashSet::new());
    factories.visit_program(program);
    factories.0
}

struct Factories<'a>(HashSet<&'a str>);

impl<'a> Visit<'a> for Factories<'a> {
    fn visit_function(&mut self, function: &Function<'a>, _: ScopeFlags) {
        if let Some(id) = &function.id {
            if count_visits(function) > 0 {
                self.0.insert(id.name.as_str());
            }
        }
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if binding_navigates(decl) {
            for id in decl.id.get_binding_identifiers() {
                self.0.insert(id.name.as_str());
            }
        }
    }

    fn visit_expression(&mut self, _: &Expression<'a>) {}
}

fn binding_navigates(decl: &VariableDeclarator<'_>) -> bool {
    let Some(init @ (Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_))) =
        decl.init.as_ref().map(Expression::get_inner_expression)
    else {
        return false;
    };
    let mut navigation = Navigation::default();
    navigation.visit_expression(init);
    navigation.0 > 0
}

pub(in super::super) fn factory_navigates(
    callee: &Expression<'_>,
    semantic: &Semantic<'_>,
) -> bool {
    let Some(id) = super::super::super::symbol(semantic, callee) else {
        return false;
    };
    match semantic.symbol_declaration(id).kind() {
        AstKind::Function(function) => count_visits(function) > 0,
        AstKind::VariableDeclarator(decl) => binding_navigates(decl),
        _ => false,
    }
}
