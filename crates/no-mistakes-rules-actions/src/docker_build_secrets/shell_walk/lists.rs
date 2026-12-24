use super::{DirState, Node, ShellWalker};

impl<'t> ShellWalker<'_, '_, 't> {
    // In a && b && c, c only runs after both a and b succeeded. Joining
    // the failure path of a && b here would lose the directory set by b.
    pub(super) fn walk_success(&mut self, node: Node<'t>, dir: &mut DirState) {
        let assigned_cd = self.directory.as_ref().is_some_and(|(at, _)| {
            node.kind() == "list" && node.child(2).is_some_and(|right| right.start_byte() == *at)
        });
        if assigned_cd {
            self.walk_children(node, dir);
        } else {
            self.walk(node, dir);
        }
    }
}
