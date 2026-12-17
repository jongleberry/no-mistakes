use super::extract_held_client_release::call_release_name;
use crate::fx::{FxHashMap, FxHashSet};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingIdentifier, Expression, ExpressionStatement, IdentifierReference, JSXIdentifier,
    ObjectMethodKind, ObjectPropertyKind, Statement, WithStatement,
};
use oxc_ast_visit::{walk, Visit};

pub(super) fn nonthrowing_calls(statements: &[Statement<'_>]) -> FxHashSet<u32> {
    let mut proof = Proof::default();
    for stmt in statements {
        let Statement::VariableDeclaration(decl) = stmt else {
            continue;
        };
        if decl.kind.is_const() {
            proof
                .declarations
                .extend(decl.declarations.iter().filter_map(|item| {
                    let id = item.id.get_binding_identifier()?;
                    empty_release(item.init.as_ref()?).then_some((id.name.as_str(), id.span.start))
                }));
        }
    }
    if proof.declarations.is_empty() {
        return FxHashSet::default();
    }
    for stmt in statements {
        proof.visit_statement(stmt);
    }
    proof
        .calls
        .into_iter()
        .filter_map(|(name, at)| proof.declarations.contains_key(name).then_some(at))
        .collect()
}

fn empty_release(init: &Expression<'_>) -> bool {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) else {
        return false;
    };
    let [ObjectPropertyKind::MethodProperty(property)] = object.properties.as_slice() else {
        return false;
    };
    let function = &property.value;
    property.kind == ObjectMethodKind::Method
        && !property.key.is_computed()
        && property
            .key
            .static_name()
            .is_some_and(|name| name == "release")
        && !function.r#async
        && !function.generator
        && function.params.items.is_empty()
        && function.params.rest.is_none()
        && function
            .body
            .as_ref()
            .is_some_and(|body| body.statements.is_empty())
}

#[derive(Default)]
struct Proof<'a> {
    declarations: FxHashMap<&'a str, u32>,
    calls: Vec<(&'a str, u32)>,
}

impl<'a> Visit<'a> for Proof<'a> {
    fn visit_expression_statement(&mut self, stmt: &ExpressionStatement<'a>) {
        if let Expression::CallExpression(call) = unwrap_ts_wrappers(&stmt.expression) {
            if call.arguments.is_empty() {
                let candidate =
                    call_release_name(call).and_then(|name| self.declarations.get_key_value(name));
                if let Some((&name, &at)) = candidate {
                    if at < call.span.start {
                        self.calls.push((name, call.span.start));
                        return;
                    }
                }
            }
        }
        walk::walk_expression_statement(self, stmt);
    }

    // Every other reference can expose the object or replace its method.
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if id.name == "eval" {
            self.declarations.clear();
        }
        self.declarations.remove(id.name.as_str());
    }

    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        if self
            .declarations
            .get(id.name.as_str())
            .is_some_and(|at| *at != id.span.start)
        {
            self.declarations.remove(id.name.as_str());
        }
    }

    fn visit_jsx_identifier(&mut self, id: &JSXIdentifier<'a>) {
        self.declarations.remove(id.name.as_str());
    }

    fn visit_with_statement(&mut self, _: &WithStatement<'a>) {
        self.declarations.clear();
    }
}
