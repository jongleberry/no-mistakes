//! Only literal-separator joins are known to leave the mapped array intact.
//! A bare reference can hand out an alias, so stop at the reference itself.
use super::{FxHashMap, IdentifierReference, Statement};
use oxc_ast::{ast::BindingIdentifier, AstKind};
use oxc_span::{GetSpan, Span};

struct Candidate {
    declaration: u32,
    scope: Span,
    until: u32,
    delayed_join: u32,
}

#[derive(Default)]
pub(super) struct Mapped {
    candidates: FxHashMap<String, Vec<Candidate>>,
    // Avoid tracking control flow outside scopes with a candidate.
    active_until: u32,
    delayed: Vec<Span>,
    join: Option<u32>,
}

impl Mapped {
    pub(super) fn declare(&mut self, id: &BindingIdentifier<'_>, statements: &[Statement<'_>]) {
        let scope = Span::new(
            statements[0].span().start,
            statements[statements.len() - 1].span().end,
        );
        self.active_until = self.active_until.max(scope.end);
        self.candidates
            .entry(id.name.to_string())
            .or_default()
            .push(Candidate {
                declaration: id.span.start,
                scope,
                until: u32::MAX,
                delayed_join: u32::MAX,
            });
    }

    pub(super) fn enter(&mut self, kind: AstKind<'_>) {
        if self.active_until != 0
            && matches!(
                kind,
                AstKind::Function(_)
                    | AstKind::ArrowFunctionExpression(_)
                    | AstKind::ForStatement(_)
                    | AstKind::ForInStatement(_)
                    | AstKind::ForOfStatement(_)
                    | AstKind::WhileStatement(_)
                    | AstKind::DoWhileStatement(_)
                    | AstKind::Class(_)
            )
        {
            let span = kind.span();
            if span.start >= self.active_until {
                self.active_until = 0;
                return;
            }
            self.delayed.retain(|outer| outer.end > span.start);
            self.delayed.push(span);
        }
    }

    pub(super) fn join(&mut self, start: u32) {
        self.join = Some(start);
    }

    pub(super) fn reference(&mut self, id: &IdentifierReference<'_>) {
        if id.span.start >= self.active_until {
            return;
        }
        let Some(candidates) = self.candidates.get_mut(id.name.as_str()) else {
            return;
        };
        let pos = id.span.start;
        for candidate in candidates
            .iter_mut()
            .filter(|c| c.scope.contains_inclusive(id.span))
        {
            // A closure may run earlier, or a loop may reach the same join again.
            let delayed = self
                .delayed
                .iter()
                .any(|span| span.start > candidate.declaration && span.end > pos);
            if self.join == Some(pos) {
                if delayed {
                    candidate.delayed_join = candidate.delayed_join.min(pos);
                }
            } else {
                candidate.until = candidate.until.min(if delayed { 0 } else { pos });
            }
        }
    }

    pub(super) fn finish(self, limits: &mut FxHashMap<u32, u32>) {
        for candidate in self.candidates.into_values().flatten() {
            let until = if candidate.until == u32::MAX {
                u32::MAX
            } else {
                candidate.until.min(candidate.delayed_join)
            };
            limits.insert(candidate.declaration, until);
        }
    }
}
