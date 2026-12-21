use super::CommentIndex;

impl CommentIndex {
    /// The innermost statement containing `offset`, as byte offsets.
    pub(super) fn statement_at(&self, offset: u32) -> Option<(u32, u32)> {
        let upto = self
            .statements
            .partition_point(|&(start, _)| start <= offset);
        self.statements[..upto]
            .iter()
            .rev()
            .find(|&&(_, end)| offset < end)
            .copied()
    }
}
