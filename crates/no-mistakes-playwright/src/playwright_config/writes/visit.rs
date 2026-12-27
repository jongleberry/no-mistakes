use super::{Mutation, SymbolId, Writes};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentPattern, BindingPattern, CallExpression, Expression,
    ForOfStatement, FormalParameter, IdentifierReference, MemberExpression, NewExpression,
    SimpleAssignmentTarget, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Visit<'a> for Writes<'_, '_> {
    fn visit_object_property_kind(&mut self, property: &oxc_ast::ast::ObjectPropertyKind<'a>) {
        if let oxc_ast::ast::ObjectPropertyKind::SpreadProperty(spread) = property {
            self.profile_read(&spread.argument);
        }
        walk::walk_object_property_kind(self, property);
    }

    fn visit_array_expression(&mut self, array: &oxc_ast::ast::ArrayExpression<'a>) {
        for element in &array.elements {
            if let Some(expression) = element.as_expression() {
                self.profile_read(expression);
            }
        }
        walk::walk_array_expression(self, array);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        self.link_assignment(assignment);
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_assignment_pattern(&mut self, pattern: &AssignmentPattern<'a>) {
        for target in self.roots(&pattern.right) {
            self.bind_pattern(&pattern.left, target);
        }
        walk::walk_assignment_pattern(self, pattern);
    }

    fn visit_formal_parameter(&mut self, param: &FormalParameter<'a>) {
        if let Some(init) = &param.initializer {
            for target in self.roots(init) {
                self.bind_pattern(&param.pattern, target);
            }
        }
        walk::walk_formal_parameter(self, param);
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.link_for_of(&statement.left, &statement.right);
        walk::walk_for_of_statement(self, statement);
    }
    fn visit_variable_declarator(&mut self, declaration: &VariableDeclarator<'a>) {
        if let Some(init) = &declaration.init {
            for target in self.roots(init) {
                self.bind_pattern(&declaration.id, target);
            }
        }
        walk::walk_variable_declarator(self, declaration);
    }

    // Rebinding a parameter does not mutate the caller's object. Oxc also
    // marks shorthand destructuring and loop binding writes on the reference.
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        if let Some(reference) = id.reference_id.get() {
            let scope = self.semantic.scoping();
            let reference = scope.get_reference(reference);
            let Some(symbol) = reference.symbol_id() else {
                return;
            };
            if let Some(mount) = self.next_mount.as_deref_mut() {
                if scope.symbol_scope_id(symbol) != scope.root_scope_id() {
                    mount
                        .local_declarations
                        .insert(id.span.start, scope.symbol_span(symbol).start);
                }
            }
            if reference.is_write() {
                self.invalid.insert(symbol, Mutation::Write);
            }
        }
    }

    // Assignments, destructuring leaves, loop targets and updates all visit this node.
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression().or_else(|| {
            target
                .get_expression()?
                .get_inner_expression()
                .as_member_expression()
        }) {
            self.member_write(member);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, expression: &UnaryExpression<'a>) {
        if expression.operator.is_delete() {
            if let Some(member) = expression.argument.get_member_expr() {
                self.member_write(member);
            }
        }
        walk::walk_unary_expression(self, expression);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.next_mount.is_some() {
            self.array_mutation(call);
            crate::property_writes::written_keys(call, |key| {
                if let Some(object) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                    for target in self.roots(object) {
                        if let Some(applied) =
                            target.apply(&[key.map(str::to_owned)], Mutation::Write)
                        {
                            self.pending.push((applied, Mutation::Write));
                        }
                    }
                }
            });
        }
        self.link_arguments(call);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, call: &NewExpression<'a>) {
        self.unknown_arguments(&call.arguments);
        walk::walk_new_expression(self, call);
    }
}
impl Writes<'_, '_> {
    pub(super) fn profile_read(&mut self, expression: &Expression<'_>) {
        let Expression::StaticMemberExpression(member) = expression.get_inner_expression() else {
            return;
        };
        let Expression::Identifier(id) = member.object.get_inner_expression() else {
            return;
        };
        if let Some(symbol) = self.symbol(id) {
            self.maps.insert((symbol, member.property.name.to_string()));
        }
    }

    pub(super) fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.semantic
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }

    pub(super) fn bind_pattern(&mut self, pattern: &BindingPattern<'_>, target: super::Target) {
        match pattern {
            BindingPattern::AssignmentPattern(assign) => self.bind_pattern(&assign.left, target),
            BindingPattern::ObjectPattern(object) => {
                for property in &object.properties {
                    let key =
                        crate::ast::property_key_name(&property.key).map(|key| key.into_owned());
                    if let Some(member) = target.clone().step(key) {
                        self.bind_pattern(&property.value, member);
                    }
                }
                if let Some(rest) = &object.rest {
                    self.bind_pattern(&rest.argument, target.wrap_shallow());
                }
            }
            other => {
                for binding in other.get_binding_identifiers() {
                    if let Some(symbol) = binding.symbol_id.get() {
                        self.aliases.entry(symbol).or_default().push(target.clone());
                    }
                }
            }
        }
    }

    pub(super) fn record(&mut self, expression: &Expression<'_>) {
        for target in self.roots(expression) {
            if let Some(applied) = target.apply(&[], Mutation::Call) {
                self.pending.push((applied, Mutation::Call));
            }
        }
    }

    pub(super) fn member_write(&mut self, member: &MemberExpression<'_>) {
        let key = self.member_key(member);
        for target in self.roots(member.object()) {
            if let Some(applied) = target.apply(std::slice::from_ref(&key), Mutation::Write) {
                self.pending.push((applied, Mutation::Write));
            }
        }
    }
}
