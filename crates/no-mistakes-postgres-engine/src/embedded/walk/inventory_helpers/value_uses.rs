//! Arguments that only hand over a value, so no SQL can run with them.
//!
//! Bindings are tracked lexically so a local name or parameter never hides or
//! impersonates an import, a global constructor, or a collection.

use super::value_uses_scan::Scan;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, FormalParameters, Program, SimpleAssignmentTarget, TSType,
    TSTypeName, UpdateExpression,
};
use oxc_ast_visit::{walk, Visit};

const TYPED_COLLECTIONS: [&str; 6] = [
    "Map",
    "Set",
    "WeakMap",
    "WeakSet",
    "ReadonlyMap",
    "ReadonlySet",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BindingKind {
    Assert,
    Collection,
    Shadowed,
}

#[derive(Default)]
struct Reassigned(FxHashSet<String>);

impl<'a> Visit<'a> for Reassigned {
    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.0.insert(id.name.to_string());
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = &expr.argument {
            self.0.insert(id.name.to_string());
        }
        walk::walk_update_expression(self, expr);
    }
}

pub(super) fn value_uses(program: &Program<'_>) -> (FxHashSet<(u32, u32)>, FxHashSet<String>) {
    let mut reassigned = Reassigned::default();
    reassigned.visit_program(program);
    let mut scan = Scan::new(&reassigned.0);
    scan.visit_program(program);
    scan.finish()
}

impl Scan<'_> {
    pub(super) fn lookup(&self, name: &str) -> Option<BindingKind> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    pub(super) fn bind(&mut self, name: String, kind: BindingKind) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, kind);
        }
    }

    pub(super) fn shadow_pattern(&mut self, pattern: &BindingPattern<'_>) {
        super::super::resolve::for_each_bound_name(pattern, &mut |name| {
            self.bind(name.to_owned(), BindingKind::Shadowed);
        });
    }

    pub(super) fn push_params(&mut self, params: &FormalParameters<'_>) {
        self.scopes.push(FxHashMap::default());
        for item in &params.items {
            let kind = match &item.pattern {
                BindingPattern::BindingIdentifier(id)
                    if !self.reassigned.contains(id.name.as_str())
                        && item
                            .type_annotation
                            .as_ref()
                            .is_some_and(|ann| self.is_collection_type(&ann.type_annotation)) =>
                {
                    BindingKind::Collection
                }
                _ => BindingKind::Shadowed,
            };
            super::super::resolve::for_each_bound_name(&item.pattern, &mut |name| {
                self.bind(name.to_owned(), kind);
            });
        }
        if let Some(rest) = &params.rest {
            self.shadow_pattern(&rest.rest.argument);
        }
    }

    fn is_collection_type(&self, ty: &TSType<'_>) -> bool {
        let TSType::TSTypeReference(reference) = ty else {
            return false;
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return false;
        };
        TYPED_COLLECTIONS.contains(&id.name.as_str()) && self.lookup(id.name.as_str()).is_none()
    }
}
