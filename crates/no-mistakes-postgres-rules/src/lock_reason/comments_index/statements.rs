use super::CommentIndex;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;

impl CommentIndex {
    /// The innermost statement containing `offset` as `(start, end, cut)`, in
    /// bytes. For ordering, `end` stops at the first control-flow body opening
    /// after `offset` (`cut`); the lock-reason fallback stops at any nested
    /// block opening, so a body comment never covers a header call.
    pub(super) fn statement_at(&self, offset: u32) -> Option<(u32, u32, bool)> {
        if !self.ordering_statements.is_empty() {
            return self.ordering_statement_at(offset);
        }
        let upto = self
            .statements
            .partition_point(|&(start, _)| start <= offset);
        let (start, end) = self.statements[..upto]
            .iter()
            .rev()
            .find(|&&(_, end)| offset < end)
            .copied()?;
        let first = self.block_opens.partition_point(|&open| open <= offset);
        match self.block_opens.get(first) {
            Some(&open) if open < end => Some((start, open, true)),
            _ => Some((start, end, false)),
        }
    }

    pub(super) fn index_statement_heads(&mut self, syntax: &LockReasonSyntax) {
        self.statement_heads = syntax
            .ordering_statements
            .iter()
            .filter(|statement| statement.is_statement)
            .map(|statement| (statement.start, statement.end))
            .collect();
        self.sole_arrows = syntax
            .sole_arrows
            .iter()
            .map(|&arrow| (arrow, syntax.arrow_parents.get(&arrow).copied().flatten()))
            .collect();
    }

    /// The start of the innermost TypeScript statement containing `offset`,
    /// unless a function other than a sole-value arrow starts between the two.
    pub(super) fn statement_head(&self, offset: u32) -> Option<u32> {
        let upto = self
            .statement_heads
            .partition_point(|&(start, _)| start <= offset);
        self.statement_heads[..upto]
            .iter()
            .rev()
            .find(|&&(_, end)| offset < end)
            .map(|&(start, _)| start)
            .filter(|&head| self.reaches(head, offset))
    }

    fn reaches(&self, head: u32, offset: u32) -> bool {
        let mut scope = self.function_scope_at(offset);
        while let Some(arrow) = scope.filter(|&start| start >= head) {
            let Some(&parent) = self.sole_arrows.get(&arrow) else {
                return false;
            };
            scope = parent;
        }
        true
    }

    /// The function scope of `offset`, then the scopes around each arrow that
    /// is the whole value of a statement: a comment above it is in one of them.
    pub(super) fn written_scopes(&self, offset: u32) -> Vec<Option<u32>> {
        std::iter::successors(Some(self.function_scope_at(offset)), |scope| {
            scope.and_then(|arrow| self.sole_arrows.get(&arrow).copied())
        })
        .collect()
    }

    fn ordering_statement_at(&self, offset: u32) -> Option<(u32, u32, bool)> {
        let upto = self
            .ordering_statements
            .partition_point(|stmt| stmt.start <= offset);
        let stmt = self.ordering_statements[..upto]
            .iter()
            .rev()
            .find(|stmt| stmt.is_statement && offset < stmt.end)?;
        let scope = self.function_scope_at(offset);
        let body_cut = self.ordering_statements[..upto]
            .iter()
            .filter(|candidate| {
                offset < candidate.end && self.function_scope_at(candidate.start) == scope
            })
            .filter_map(|candidate| candidate.body.map(|(body_start, _)| body_start))
            .filter(|&body_start| offset < body_start && body_start < stmt.end)
            .min();
        match body_cut {
            Some(cut) => Some((stmt.start, cut, true)),
            None => Some((stmt.start, stmt.end, false)),
        }
    }

    /// True when `target` lies inside a control-flow body that does not enclose `offset`.
    pub(super) fn in_foreign_body(&self, offset: u32, target: u32) -> bool {
        let upto = self
            .ordering_statements
            .partition_point(|stmt| stmt.start <= target);
        self.ordering_statements[..upto].iter().any(|stmt| {
            stmt.body.is_some_and(|(body_start, body_end)| {
                body_start <= target
                    && target < body_end
                    && !(body_start <= offset && offset < body_end)
            })
        })
    }

    /// The last position a comment may start at for the lock at `offset` to
    /// count it, from the non-last siblings (match arm, branch, argument,
    /// element, field) that hold the lock and have a lock in a later sibling
    /// of their group. A sibling with no lock after it takes a reason trailing
    /// the statement. Otherwise the window ends at the sibling's separator when
    /// the next sibling is on the same line (a reason after it belongs to
    /// that sibling), or at the end of its line.
    pub(super) fn sibling_limit(&self, offset: u32) -> Option<(usize, usize)> {
        let upto = self.siblings.partition_point(|s| s.start <= offset);
        self.siblings[..upto]
            .iter()
            .filter(|s| offset < s.end && self.lock_between(s.end, s.reach))
            .map(|s| {
                let end = self.position(s.end as usize);
                if s.tight {
                    end
                } else {
                    (end.0, usize::MAX)
                }
            })
            .min()
    }

    /// Where the earlier siblings of the lock at `offset`, in the same group,
    /// hold their own text: from their start to their separator when the next
    /// sibling is on the same line, otherwise to the expression's end. A
    /// comment starting there never covers this lock.
    pub(super) fn earlier_sibling_spans(
        &self,
        offset: u32,
    ) -> Vec<((usize, usize), (usize, usize))> {
        let upto = self.siblings.partition_point(|s| s.start <= offset);
        self.siblings[..upto]
            .iter()
            .filter(|s| s.end <= offset && offset < s.reach)
            .map(|s| {
                (
                    self.position(s.start as usize),
                    self.position(s.end as usize),
                )
            })
            .collect()
    }

    fn lock_between(&self, start: u32, end: u32) -> bool {
        let first = self.lock_offsets.partition_point(|&lock| lock < start);
        self.lock_offsets.get(first).is_some_and(|&lock| lock < end)
    }
}
