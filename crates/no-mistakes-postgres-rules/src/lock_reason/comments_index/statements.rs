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
}
