use crate::extract_visitor::QueueVisitor;
use crate::facts::FileFacts;
use oxc_ast::ast::{Expression, SwitchStatement};
use oxc_syntax::operator::BinaryOperator;

use std::ops::RangeInclusive;
use std::sync::Arc;

mod members;

#[derive(Debug)]
enum Label {
    Literal(String),
    Imported(String),
    Member((String, String)),
    Unknown,
    Default,
}

/// The labels of one job-name switch are shared by every enqueue in its arms.
#[derive(Debug, Clone)]
pub struct DedupCase {
    labels: Arc<[Label]>,
    reaching: RangeInclusive<usize>,
    outer: Option<Arc<Self>>,
    guards: Option<Arc<Fallthrough>>,
}

#[derive(Debug)]
struct Fallthrough {
    through: usize,
    condition: DedupCase,
    previous: Option<Arc<Self>>,
}

impl DedupCase {
    fn label(visitor: &mut QueueVisitor<'_>, test: &Expression<'_>) -> Label {
        if let Expression::StaticMemberExpression(member) = test.get_inner_expression() {
            return members::label(visitor, member).unwrap_or(Label::Unknown);
        }
        match crate::extract_processor::dispatch_value(visitor, test, true) {
            (Some(name), _) => Label::Literal(name),
            (_, Some(local)) => {
                // Dispatch coverage excludes inequalities and nested callbacks.
                visitor.facts.dedup_job_imports.push(local.clone());
                Label::Imported(local)
            }
            _ => Label::Unknown,
        }
    }

    // Model equality as a switch with one case and a default arm. Only the
    // self-dedup check uses this restriction, independently of worker coverage.
    pub(crate) fn condition(
        visitor: &mut QueueVisitor<'_>,
        expr: &Expression<'_>,
    ) -> Option<(Self, bool)> {
        let Expression::BinaryExpression(test) = expr.get_inner_expression() else {
            return None;
        };
        let positive = match test.operator {
            BinaryOperator::StrictEquality | BinaryOperator::Equality => true,
            BinaryOperator::StrictInequality | BinaryOperator::Inequality => false,
            _ => return None,
        };
        let value = if visitor.tracks_job_name(&test.left) {
            &test.right
        } else if visitor.tracks_job_name(&test.right) {
            &test.left
        } else {
            return None;
        };
        Some((
            Self {
                labels: Arc::new([Self::label(visitor, value), Label::Default]),
                reaching: 0..=0,
                guards: None,
                outer: visitor.current_case.clone().map(Arc::new),
            },
            positive,
        ))
    }

    pub(crate) fn new(visitor: &mut QueueVisitor<'_>, stmt: &SwitchStatement<'_>) -> Self {
        let labels = stmt
            .cases
            .iter()
            .map(|case| {
                let Some(test) = &case.test else {
                    return Label::Default;
                };
                Self::label(visitor, test)
            })
            .collect();
        Self {
            labels,
            guards: None,
            outer: visitor.current_case.clone().map(Arc::new),
            reaching: 0..=0,
        }
    }

    pub(crate) fn arm(&self, reaching: RangeInclusive<usize>) -> Self {
        Self {
            reaching,
            ..self.clone()
        }
    }

    // Direct entry into a later case bypasses guards in earlier bodies.
    pub(crate) fn restrict_fallthrough(&mut self, through: usize, mut condition: Self) {
        condition.outer = None;
        self.guards = Some(Arc::new(Fallthrough {
            through,
            condition,
            previous: self.guards.take(),
        }));
    }

    fn reaches(&self, index: usize, job: &str, file: Option<&FileFacts>) -> Option<bool> {
        if !self.reaching.contains(&index) {
            return Some(false);
        }
        let guards = std::iter::successors(self.guards.as_deref(), |g| g.previous.as_deref())
            .take_while(|g| index <= g.through)
            .map(|g| &g.condition);
        Self::all_allow(guards, job, file)
    }

    pub(crate) fn matches(&self, job: &str, file: Option<&FileFacts>) -> Option<bool> {
        let cases = std::iter::successors(Some(self), |case| case.outer.as_deref());
        Self::all_allow(cases, job, file)
    }

    fn all_allow<'a>(
        cases: impl Iterator<Item = &'a Self>,
        job: &str,
        file: Option<&FileFacts>,
    ) -> Option<bool> {
        let mut result = Some(true);
        for case in cases {
            match case.allows(job, file) {
                Some(false) => return Some(false),
                None => result = None,
                Some(true) => {}
            }
        }
        result
    }

    /// A switch enters at the first matching label, or at default if none match.
    /// Unknown labels matter only if they could change whether this body runs.
    fn allows(&self, job: &str, file: Option<&FileFacts>) -> Option<bool> {
        let mut fallback = Some(false);
        let mut uncertain = None;
        for (index, label) in self.labels.iter().enumerate() {
            let reaches = || self.reaches(index, job, file);
            let name = match label {
                Label::Literal(value) => Some(value),
                Label::Imported(local) => file
                    .and_then(|f| f.resolved_job_imports.get(local))
                    .and_then(Option::as_ref),
                Label::Member(key) => file
                    .and_then(|f| f.case_members.get(key))
                    .and_then(Option::as_ref),
                Label::Unknown => None,
                Label::Default => {
                    fallback = reaches();
                    continue;
                }
            };
            match name {
                Some(value) if value == job => {
                    fallback = reaches();
                    break;
                }
                Some(_) => {}
                None if uncertain.is_some_and(|prior| prior != reaches()) => return None,
                None => uncertain = Some(reaches()),
            }
        }
        uncertain
            .is_none_or(|reaches| reaches == fallback)
            .then_some(fallback)
            .flatten()
    }
}
