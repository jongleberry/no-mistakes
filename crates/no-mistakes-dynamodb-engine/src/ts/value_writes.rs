//! Where a variable or a member of an object is set to more than an absent value.
//! A write that runs at another time than the code around it shows that an absent
//! value proves nothing about what a later read sees.

use super::literals::unwrap_ast;
use super::local_clients::{is_absence_literal, LocalClientIndex};
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTargetPropertyIdentifier, Expression,
    Function, IdentifierReference, MemberExpression, Program, SimpleAssignmentTarget,
    UnaryOperator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::Span;
use oxc_syntax::{operator::AssignmentOperator, scope::ScopeFlags};
use rustc_hash::FxHashMap;

/// The writes of each binding.
#[derive(Default)]
pub(in crate::ts) struct ValueWrites(FxHashMap<u32, Vec<Write>>);

pub(in crate::ts) struct Write {
    place: Place,
    pub(in crate::ts) at: u32,
    /// The function that holds the write.
    within: Span,
}

enum Place {
    Variable,
    /// `None` for a key that is not known.
    Member(Option<String>),
}

impl ValueWrites {
    pub(in crate::ts) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn of(&self, binding: u32) -> &[Write] {
        self.0.get(&binding).map_or(&[], Vec::as_slice)
    }

    pub(in crate::ts) fn sets_member(
        &self,
        binding: u32,
        member: &str,
        counts: impl Fn(&Write) -> bool,
    ) -> bool {
        self.of(binding).iter().any(|write| {
            matches!(&write.place, Place::Member(key)
                if key.as_deref().is_none_or(|key| key == member))
                && counts(write)
        })
    }
}

impl LocalClientIndex {
    /// Whether the variable is given only absent values after its declaration.
    pub(in crate::ts) fn stays_absent(&self, binding: u32) -> bool {
        let mut writes = self.value_writes.of(binding).iter();
        !self.has_eval_or_with
            && !self.redeclared.contains(&binding)
            && !writes.any(|write| matches!(write.place, Place::Variable))
    }

    /// Whether another function than the one around `object` sets this member of it.
    pub(in crate::ts) fn member_set_elsewhere(
        &self,
        object: &IdentifierReference<'_>,
        member: &str,
    ) -> bool {
        self.bindings.get(&object.span.start).is_some_and(|&id| {
            let elsewhere = |write: &Write| !write.within.contains_inclusive(object.span);
            self.value_writes.sets_member(id, member, elsewhere)
        })
    }
}

pub(in crate::ts) fn collect(program: &Program<'_>, bindings: &FxHashMap<u32, u32>) -> ValueWrites {
    let mut found = Collector {
        bindings,
        within: vec![program.span],
        writes: ValueWrites::default(),
    };
    found.visit_program(program);
    found.writes
}

struct Collector<'s> {
    bindings: &'s FxHashMap<u32, u32>,
    within: Vec<Span>,
    writes: ValueWrites,
}

impl Collector<'_> {
    fn record(&mut self, id: &IdentifierReference<'_>, place: Place) {
        let at = id.span.start;
        if let (Some(&binding), Some(&within)) = (self.bindings.get(&at), self.within.last()) {
            let write = Write { place, at, within };
            self.writes.0.entry(binding).or_default().push(write);
        }
    }

    fn record_member(&mut self, member: &MemberExpression<'_>) {
        if matches!(member, MemberExpression::PrivateFieldExpression(_)) {
            return;
        }
        if let Expression::Identifier(id) = unwrap_ast(member.object()) {
            let key = member
                .static_property_name()
                .and_then(|key| key.as_str().map(str::to_owned));
            self.record(id, Place::Member(key));
        }
    }

    fn is_absent(&self, value: &Expression<'_>) -> bool {
        is_absence_literal(value, self.bindings)
            || matches!(unwrap_ast(value), Expression::UnaryExpression(unary)
                if unary.operator == UnaryOperator::Void)
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.within.push(function.span);
        walk::walk_function(self, function, flags);
        self.within.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.within.push(arrow.span);
        walk::walk_arrow_function_expression(self, arrow);
        self.within.pop();
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        if assign.operator != AssignmentOperator::Assign || !self.is_absent(&assign.right) {
            walk::walk_assignment_expression(self, assign);
        }
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.record(id, Place::Variable);
        } else if let Some(member) = target.as_member_expression() {
            self.record_member(member);
        } else if let Some(wrapped) = target.get_expression().map(unwrap_ast) {
            if let Expression::Identifier(id) = wrapped {
                self.record(id, Place::Variable);
            } else if let Some(member) = wrapped.as_member_expression() {
                self.record_member(member);
            }
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        target: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.record(&target.binding, Place::Variable);
        walk::walk_assignment_target_property_identifier(self, target);
    }
}
