use super::CommentIndex;

impl CommentIndex {
    /// The innermost statement containing `offset` as `(start, end, cut)`, in
    /// bytes. `end` stops at the first nested block's `{` after `offset`
    /// (`cut`), so a comment inside a body never covers a lock in the header.
    pub(super) fn statement_at(&self, offset: u32) -> Option<(u32, u32, bool)> {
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
    /// hold their own text, from their start to their separator. A comment
    /// there belongs to that sibling, so it never covers this lock. A comment
    /// before the first sibling covers the whole group.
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
