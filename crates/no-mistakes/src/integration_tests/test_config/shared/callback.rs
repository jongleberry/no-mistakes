//! Follow the identity of returned values and writes separately. A fresh object
//! created in the return cannot have escaped to an earlier unrelated call.
use super::super::shared_project_arrays::FnMap;
use super::{property_key_name, unwrap_ts_wrappers};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, CallExpression, Expression, ForOfStatement,
    ForStatementLeft, Function, FunctionBody, IdentifierReference, ObjectProperty, ReturnStatement,
    Statement, UnaryExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeMap, BTreeSet};

type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

pub(in crate::integration_tests::test_config) fn changed<'a>(
    body: &'a FunctionBody<'a>,
    value: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    functions: &FnMap<'a>,
    selects: fn(&str) -> bool,
    reader: &dyn Fn(&Expression<'a>) -> bool,
    constant: impl Fn(&str) -> bool,
) -> bool {
    let mut returned = Names::new(bindings, selects);
    returned.visit_expression(value);
    let mut effects = Effects {
        writes: Names::new(bindings, |_| true),
        reader,
        functions: functions.clone(),
        called: BTreeSet::new(),
        returns: 0,
    };
    for statement in &body.statements {
        if let Statement::FunctionDeclaration(f) = statement {
            if let (Some(name), Some(body)) = (&f.id, &f.body) {
                effects.functions.insert(name.name.to_string(), body);
            }
        }
    }
    effects.visit_function_body(body);
    effects.returns != 1
        || effects
            .writes
            .seen
            .intersection(&returned.seen)
            .any(|name| !constant(name))
}

struct Names<'a, 'b> {
    bindings: &'b Bindings<'a>,
    seen: BTreeSet<String>,
    selects: fn(&str) -> bool,
}
impl<'a, 'b> Names<'a, 'b> {
    fn new(bindings: &'b Bindings<'a>, selects: fn(&str) -> bool) -> Self {
        Self {
            bindings,
            seen: BTreeSet::new(),
            selects,
        }
    }
    fn follow(&mut self, name: &str) {
        if self.seen.insert(name.to_owned()) {
            if let Some(value) = self.bindings.get(name).copied() {
                self.visit_expression(value);
            }
        }
    }
}
impl<'a> Visit<'a> for Names<'a, '_> {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.follow(id.name.as_str());
    }
    fn visit_object_property(&mut self, p: &ObjectProperty<'a>) {
        if property_key_name(&p.key)
            .as_deref()
            .is_none_or(self.selects)
        {
            self.visit_expression(&p.value);
        }
    }
}

struct Effects<'a, 'c> {
    reader: &'c dyn Fn(&Expression<'a>) -> bool,
    writes: Names<'a, 'c>,
    functions: FnMap<'a>,
    called: BTreeSet<String>,
    returns: usize,
}

impl Effects<'_, '_> {
    fn call(&mut self, name: &str) {
        if !self.called.insert(name.to_owned()) {
            return;
        }
        let returns = self.returns;
        if let Some(body) = self.functions.get(name).copied() {
            self.visit_function_body(body);
            // A helper can create its own alias before mutating a captured object.
            let locals = super::function_body_bindings(body);
            let mut aliases = Names::new(&locals, |_| true);
            for name in &self.writes.seen {
                if let Some(value) = locals.get(name) {
                    aliases.visit_expression(value);
                }
            }
            for name in aliases.seen {
                self.writes.follow(&name);
            }
        } else if let Some(value) = self.writes.bindings.get(name).copied() {
            match unwrap_ts_wrappers(value) {
                Expression::ArrowFunctionExpression(f) => self.visit_arrow_function_body(&f.body),
                Expression::FunctionExpression(f) => {
                    if let Some(body) = &f.body {
                        self.visit_function_body(body);
                    }
                }
                Expression::Identifier(id) => self.call(id.name.as_str()),
                _ => {}
            }
        }
        self.returns = returns;
    }
}

impl<'a> Visit<'a> for Effects<'a, '_> {
    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        self.returns += 1;
        walk::walk_return_statement(self, stmt);
    }
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if (self.reader)(&call.callee) {
            return self.visit_arguments(&call.arguments);
        }
        match unwrap_ts_wrappers(&call.callee) {
            Expression::Identifier(id) => self.call(id.name.as_str()),
            Expression::StaticMemberExpression(m) => self.writes.visit_expression(&m.object),
            Expression::ComputedMemberExpression(m) => self.writes.visit_expression(&m.object),
            _ => {}
        }
        self.writes.visit_arguments(&call.arguments);
        walk::walk_call_expression(self, call);
    }
    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        walk::walk_for_of_statement(self, stmt);
        if let ForStatementLeft::VariableDeclaration(decl) = &stmt.left {
            for item in &decl.declarations {
                for id in item.id.get_binding_identifiers() {
                    if self.writes.seen.contains(id.name.as_str()) {
                        self.writes.visit_expression(&stmt.right);
                    }
                }
            }
        }
    }
    fn visit_assignment_expression(&mut self, a: &AssignmentExpression<'a>) {
        self.writes.visit_assignment_target(&a.left);
        self.visit_expression(&a.right);
    }
    fn visit_update_expression(&mut self, u: &UpdateExpression<'a>) {
        self.writes.visit_update_expression(u);
    }
    fn visit_unary_expression(&mut self, u: &UnaryExpression<'a>) {
        if u.operator == UnaryOperator::Delete {
            self.writes.visit_expression(&u.argument);
        }
        walk::walk_unary_expression(self, u);
    }
}
