use super::{Addition, HandlerIndex, Reference};
use crate::fx::{FxHashMap, FxHashSet};
use crate::ts_queues::usage::root_binding::member_binding;
use oxc_ast::ast::{
    AssignmentExpression, CallExpression, Class, Expression, ForInStatement, ForOfStatement,
    ForStatementLeft, Function, IdentifierReference, MemberExpression, NewExpression, Statement,
    TaggedTemplateExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::scope::ScopeFlags;

#[path = "handler_calls.rs"]
mod handler_calls;

pub(super) struct Collector<'s> {
    scoping: &'s Scoping,
    index: HandlerIndex,
    /// What the names being visited are assigned.
    assigned: Option<Span>,
    /// The member that is read of the binding whose name starts here.
    read_members: FxHashMap<u32, Vec<String>>,
    /// The `const` bindings that are declared as an object literal.
    literals: FxHashSet<SymbolId>,
}

impl<'s> Collector<'s> {
    pub(super) fn new(scoping: &'s Scoping) -> Self {
        Self {
            scoping,
            index: HandlerIndex::default(),
            assigned: None,
            read_members: FxHashMap::default(),
            literals: FxHashSet::default(),
        }
    }

    pub(super) fn finish(mut self) -> HandlerIndex {
        // What another value does with its members is not in sight.
        for reference in &mut self.index.references {
            if !self.literals.contains(&reference.symbol) {
                reference.member.clear();
            }
        }
        self.index.references.sort_by_key(|reference| reference.at);
        self.index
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

    fn add(&mut self, symbol: SymbolId, addition: Addition) {
        let additions = self.index.additions.entry(symbol).or_default();
        additions.push(addition);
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
        let member = self.read_members.remove(&at).unwrap_or_default();
        let reference = Reference { at, symbol, member };
        self.index.references.push(reference);
        let written = flags.is_write() || flags.is_member_write_target();
        if let Some(value) = self.assigned.filter(|_| written) {
            self.add(symbol, Addition::of(value));
        }
    }

    fn visit_member_expression(&mut self, member: &MemberExpression<'a>) {
        // `registry.email` and `registry.email[name]` read `email` only. The
        // outermost member of a chain is visited first and says the most, unless
        // a call hides its path, as in `registry.email.load().then`.
        if let Some((root, path)) = member_binding(member).filter(|(_, path)| !path.is_empty()) {
            self.read_members.entry(root.span.start).or_insert(path);
        }
        walk::walk_member_expression(self, member);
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
        let init = declarator
            .init
            .as_ref()
            .map(Expression::get_inner_expression);
        if let Some(Expression::ObjectExpression(_)) = init {
            let id = declarator.id.get_binding_identifier();
            let symbol = id.and_then(|id| id.symbol_id.get());
            let constant = |id: &SymbolId| self.scoping.symbol_flags(*id).is_const_variable();
            self.literals.extend(symbol.filter(constant));
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.called(&call.callee);
        self.call(&call.callee, &call.arguments);
        walk::walk_call_expression(self, call);
    }

    fn visit_tagged_template_expression(&mut self, tagged: &TaggedTemplateExpression<'a>) {
        self.called(&tagged.tag);
        walk::walk_tagged_template_expression(self, tagged);
    }

    fn visit_new_expression(&mut self, new_expression: &NewExpression<'a>) {
        let callee = &new_expression.callee;
        // A worker only runs what it is given.
        if matches!(callee, Expression::Identifier(id) if id.name == "Worker") {
            let handler = new_expression.arguments.get(1).map(GetSpan::span);
            let handlers = handler.map(|handler| (handler, Vec::new()));
            self.index.handlers.extend(handlers);
        } else {
            self.called(callee);
            self.call(callee, &new_expression.arguments);
        }
        walk::walk_new_expression(self, new_expression);
    }
}
