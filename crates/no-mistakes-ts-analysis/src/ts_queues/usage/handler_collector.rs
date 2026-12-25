use super::{Addition, HandlerIndex};
use crate::ts_queues::usage::root_binding::root_binding;
use oxc_ast::ast::{
    Argument, AssignmentExpression, CallExpression, Class, Expression, ForInStatement,
    ForOfStatement, ForStatementLeft, Function, IdentifierReference, NewExpression, Statement,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;

pub(super) struct Collector<'s> {
    scoping: &'s Scoping,
    pub(super) index: HandlerIndex,
    /// What the names being visited are assigned.
    assigned: Option<Span>,
}

impl<'s> Collector<'s> {
    pub(super) fn new(scoping: &'s Scoping) -> Self {
        Self {
            scoping,
            index: HandlerIndex::default(),
            assigned: None,
        }
    }

    fn symbol(&self, identifier: &IdentifierReference) -> Option<SymbolId> {
        let reference = identifier.reference_id.get()?;
        self.scoping.get_reference(reference).symbol_id()
    }

    fn declare(&mut self, symbol: Option<SymbolId>, span: Span) {
        if let Some(symbol) = symbol {
            let spans = self.index.declarations.entry(symbol).or_default();
            spans.push(span);
        }
    }

    fn add(&mut self, symbol: SymbolId, span: Span, method_of: Option<SymbolId>) {
        let additions = self.index.additions.entry(symbol).or_default();
        additions.push(Addition { span, method_of });
    }

    /// What a call is given can stay in the binding whose method it is, and in
    /// every binding it is passed, together with what the callee itself uses.
    fn call(&mut self, callee: &Expression, arguments: &[Argument]) {
        let Some((first, last)) = arguments.first().zip(arguments.last()) else {
            return;
        };
        let given = Span::new(first.span().start, last.span().end);
        let method_of = root_binding(callee).and_then(|root| self.symbol(root));
        if let Some(root) = method_of {
            self.add(root, given, None);
        }
        for argument in arguments {
            let expression = match argument {
                Argument::SpreadElement(spread) => Some(&spread.argument),
                argument => argument.as_expression(),
            };
            let expression = expression.map(Expression::get_inner_expression);
            let Some(Expression::Identifier(identifier)) = expression else {
                continue;
            };
            if let Some(passed) = self.symbol(identifier) {
                self.add(passed, given, None);
                self.add(passed, callee.span(), method_of);
            }
        }
    }

    fn assigning(&mut self, value: Span, target: impl FnOnce(&mut Self)) {
        let outer = self.assigned.replace(value);
        target(self);
        self.assigned = outer;
    }

    /// Each round of a loop puts a part of `right` into the names of its head.
    fn loop_over<'a>(
        &mut self,
        left: &ForStatementLeft<'a>,
        right: &Expression<'a>,
        body: &Statement<'a>,
    ) {
        self.assigning(right.span(), |collector| {
            collector.visit_for_statement_left(left);
        });
        self.visit_expression(right);
        self.visit_statement(body);
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        let Some(reference) = identifier.reference_id.get() else {
            return;
        };
        let reference = self.scoping.get_reference(reference);
        let flags = reference.flags();
        let Some(symbol) = reference.symbol_id().filter(|_| flags.is_value()) else {
            return;
        };
        let at = identifier.span.start;
        self.index.references.push((at, symbol));
        let written = flags.is_write() || flags.is_member_write_target();
        if let Some(value) = self.assigned.filter(|_| written) {
            self.add(symbol, value, None);
        }
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        self.assigning(assignment.right.span(), |collector| {
            collector.visit_assignment_target(&assignment.left);
        });
        self.visit_expression(&assignment.right);
    }

    fn visit_for_of_statement(&mut self, statement: &ForOfStatement<'a>) {
        self.loop_over(&statement.left, &statement.right, &statement.body);
    }

    fn visit_for_in_statement(&mut self, statement: &ForInStatement<'a>) {
        self.loop_over(&statement.left, &statement.right, &statement.body);
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        let symbol = function.id.as_ref().and_then(|id| id.symbol_id.get());
        self.declare(symbol, function.span);
        walk::walk_function(self, function, flags);
    }

    fn visit_class(&mut self, class: &Class<'a>) {
        let symbol = class.id.as_ref().and_then(|id| id.symbol_id.get());
        self.declare(symbol, class.span);
        walk::walk_class(self, class);
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        // The whole declarator, for the defaults of a destructured name.
        let value = declarator.init.as_ref().map(|_| declarator.span);
        if let Some(value) = value.or(self.assigned) {
            for id in declarator.id.get_binding_identifiers() {
                self.declare(id.symbol_id.get(), value);
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.call(&call.callee, &call.arguments);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, new_expression: &NewExpression<'a>) {
        let callee = &new_expression.callee;
        // A worker only runs what it is given.
        if matches!(callee, Expression::Identifier(id) if id.name == "Worker") {
            let handler = new_expression.arguments.get(1).map(GetSpan::span);
            let handlers = handler.map(|handler| (handler, Vec::new()));
            self.index.handlers.extend(handlers);
        } else {
            self.call(callee, &new_expression.arguments);
        }
        walk::walk_new_expression(self, new_expression);
    }
}
