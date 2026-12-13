use super::object_bindings::ObjectBindings;
use super::values::JobFrame;
use oxc_ast::ast::{Expression, IdentifierReference, ObjectExpression};
use oxc_semantic::Scoping;
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;
use rustc_hash::FxHashSet;
use std::collections::HashMap;

mod eval;
mod members;
pub use members::{extract_member, MemberLookup};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebounceTtlVerdict {
    Clean,
    Finding,
    Abstain,
}

pub struct DebounceEvaluator<'a, 'ctx> {
    pub object_bindings: &'ctx ObjectBindings<'a>,
    pub const_strings: &'ctx HashMap<String, String>,
    pub scoping: Option<&'ctx Scoping>,
    pub job_frames: &'ctx [JobFrame],
}

impl<'a> DebounceEvaluator<'a, '_> {
    pub fn options(&self, expr: &Expression<'a>) -> DebounceTtlVerdict {
        eval::eval_options(self, expr, expr.span().start, &mut FxHashSet::default())
    }

    pub fn dedup(&self, expr: &Expression<'a>) -> DebounceTtlVerdict {
        eval::eval_dedup_expr(
            self,
            expr,
            expr.span().start,
            &mut FxHashSet::default(),
            &mut 64,
        )
    }

    pub fn queue_options(&self, expr: &Expression<'a>) -> Option<DebounceTtlVerdict> {
        if eval::is_known_absent_options(self, expr, expr.span().start, 0) {
            return None;
        }
        self.member_verdict(members::extract_member_from_expr(
            expr,
            expr.span().start,
            "defaultJobOptions",
            self.object_bindings,
            &mut FxHashSet::default(),
            &mut 32,
        ))
    }

    pub fn job_options(&self, object: &ObjectExpression<'a>) -> Option<DebounceTtlVerdict> {
        self.member_verdict(extract_member(
            object,
            "opts",
            self.object_bindings,
            &mut FxHashSet::default(),
            &mut 32,
        ))
    }

    fn member_verdict(&self, member: MemberLookup<'a, '_>) -> Option<DebounceTtlVerdict> {
        match member {
            MemberLookup::Absent => None,
            MemberLookup::Unknown => Some(DebounceTtlVerdict::Abstain),
            MemberLookup::Found(expr) => Some(self.options(expr)),
        }
    }

    fn referenced_symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.scoping?
            .get_reference(id.reference_id.get()?)
            .symbol_id()
    }
}

#[cfg(test)]
mod tests;
