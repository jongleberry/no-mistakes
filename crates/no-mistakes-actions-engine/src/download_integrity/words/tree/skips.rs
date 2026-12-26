use super::Walker;
use crate::download_integrity::words::skip_comment;
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn collect_skip_lines(&mut self, root: Node<'_>) {
        let mut stack = vec![root];
        while let Some(node) = stack.pop() {
            match node.kind() {
                "comment" => self.record_skip_comment(node),
                "command_substitution" | "process_substitution" | "heredoc_body" => {}
                _ => {
                    let start = stack.len();
                    let mut cursor = node.walk();
                    stack.extend(node.children(&mut cursor));
                    stack[start..].reverse();
                }
            }
        }
    }

    fn record_skip_comment(&mut self, node: Node<'_>) {
        let raw = &self.script[node.byte_range()];
        let Some(body) = raw.strip_prefix('#') else {
            return;
        };
        if !skip_comment(body) {
            return;
        }
        let line_start = self.script[..node.start_byte()]
            .rfind('\n')
            .map_or(0, |pos| pos + 1);
        let standalone = self.script[line_start..node.start_byte()]
            .chars()
            .all(char::is_whitespace);
        self.skip_lines
            .push(node.start_position().row + 1 + usize::from(standalone));
    }
}
