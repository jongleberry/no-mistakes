//! A callback can expose a setting without writing it directly. Compare the
//! values reachable from its return with everything its prefix can reach.
use super::super::shared_project_arrays::FnMap;
use super::{inert_statement, property_key_name};
use oxc_ast::ast::{
    ArrowFunctionExpression, CallExpression, Expression, Function, FunctionBody,
    IdentifierReference, ObjectProperty, ReturnStatement, Statement,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeMap, BTreeSet};

type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

pub(in crate::integration_tests::test_config) fn changed<'a>(
    body: &'a FunctionBody<'a>,
    value: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    functions: &FnMap<'a>,
    selects: fn(&str) -> bool,
    reader: impl Fn(&Expression<'a>) -> bool,
    constant: impl Fn(&str) -> bool,
) -> bool {
    let Some((Statement::ReturnStatement(_), prefix)) = body.statements.split_last() else {
        return true;
    };
    let mut returned = Names::new(bindings, functions, Some(selects));
    returned.visit_expression(value);
    let mut exposed = Names::new(bindings, functions, None);
    exposed.setup_value = !selects("include") && (selects("setupFiles") || selects("globalSetup"));
    for statement in prefix {
        // Plain const aliases are followed from their uses through bindings.
        if !inert_statement(statement) && !reader_declaration(statement, &reader) {
            exposed.visit_statement(statement);
        }
    }
    exposed.early_return
        || exposed.opaque
        || exposed.has_unfollowed_binding()
        || exposed
            .seen
            .intersection(&returned.seen)
            .any(|name| !constant(name))
}

// A known config constructor only reads its inputs. Still inspect the
// statement if evaluating any argument could itself expose a setting.
fn reader_declaration<'a>(
    statement: &Statement<'a>,
    reader: &impl Fn(&Expression<'a>) -> bool,
) -> bool {
    let Statement::VariableDeclaration(vars) = statement else {
        return false;
    };
    vars.kind.is_const()
        && vars.declarations.iter().all(|item| {
            let Some(Expression::CallExpression(call)) = &item.init else {
                return false;
            };
            super::binding_identifier_name(&item.id).is_some()
                && reader(&call.callee)
                && call
                    .arguments
                    .iter()
                    .all(|arg| arg.as_expression().is_some_and(super::inert_value))
        })
}

struct Names<'a, 'b> {
    bindings: &'b Bindings<'a>,
    functions: &'b FnMap<'a>,
    seen: BTreeSet<String>,
    selects: Option<fn(&str) -> bool>,
    nested: bool,
    early_return: bool,
    opaque: bool,
    setup_value: bool,
}

impl<'a, 'b> Names<'a, 'b> {
    fn new(
        bindings: &'b Bindings<'a>,
        functions: &'b FnMap<'a>,
        selects: Option<fn(&str) -> bool>,
    ) -> Self {
        Self {
            bindings,
            functions,
            seen: BTreeSet::new(),
            selects,
            nested: false,
            early_return: false,
            opaque: false,
            setup_value: false,
        }
    }

    // Missing values can be globals or module declarations we cannot follow.
    // Compare spans because a callback local can shadow a module binding
    // referenced inside a helper.
    fn has_unfollowed_binding(&self) -> bool {
        self.seen.iter().any(|name| {
            let Some(expected) = self.functions.declarations().get(name) else {
                return false;
            };
            expected.is_none_or(|span| {
                self.bindings
                    .get(name)
                    .is_none_or(|init| init.span() != span)
                    && self
                        .functions
                        .get(name)
                        .is_none_or(|body| body.span != span)
            })
        })
    }

    fn nested(&mut self, visit: impl FnOnce(&mut Self)) {
        let previous = self.nested;
        self.nested = true;
        visit(self);
        self.nested = previous;
    }
}

impl<'a> Visit<'a> for Names<'a, '_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        let name = id.name.as_str();
        if !self.seen.insert(name.to_owned()) {
            return;
        }
        if let Some(value) = self.bindings.get(name).copied() {
            self.visit_expression(value);
        }
        if let Some(body) = self.functions.get(name).copied() {
            self.nested(|this| this.visit_function_body(body));
        }
    }

    fn visit_expression(&mut self, expr: &Expression<'a>) {
        // A resolved filename does not retain the path library or its arguments.
        if self.setup_value && module::separate_value(expr, self.bindings) {
            return;
        }
        // A container can use arbitrary keys, even when its member supplies
        // a setting with a known key.
        let selects = self.selects;
        if expr.is_member_expression() {
            self.selects = None;
        }
        walk::walk_expression(self, expr);
        self.selects = selects;
    }

    fn visit_object_property(&mut self, p: &ObjectProperty<'a>) {
        if let Some(selects) = self.selects {
            if property_key_name(&p.key).as_deref().is_none_or(selects) {
                self.visit_expression(&p.value);
            }
        } else {
            walk::walk_object_property(self, p);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.selects.is_some()
            && matches!(&call.callee, Expression::Identifier(id)
            if !self.bindings.contains_key(id.name.as_str()) && !self.functions.contains_key(id.name.as_str()))
        {
            // A factory's identity is distinct from the value it constructs.
            self.visit_arguments(&call.arguments);
        } else {
            // Direct eval can reference a local without naming it in the AST.
            self.opaque |= call.callee.is_specific_id("eval");
            walk::walk_call_expression(self, call);
        }
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        self.early_return |= !self.nested;
        walk::walk_return_statement(self, stmt);
    }

    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        self.nested(|this| walk::walk_function(this, f, flags));
    }

    fn visit_arrow_function_expression(&mut self, f: &ArrowFunctionExpression<'a>) {
        self.nested(|this| walk::walk_arrow_function_expression(this, f));
    }
}

mod module;
pub(in crate::integration_tests::test_config) use module::module_changes;
