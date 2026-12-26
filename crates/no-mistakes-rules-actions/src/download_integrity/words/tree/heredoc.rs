use super::Walker;
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk_heredoc(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        let quoted = node.named_children(&mut cursor).any(|child| {
            child.kind() == "heredoc_start"
                && self.script[child.byte_range()].contains(['\'', '"', '\\'])
        });
        let operator = self.char_offset(node.start_byte());
        let mut cursor = node.walk();
        for (index, child) in (0u32..).zip(node.children(&mut cursor)) {
            if !child.is_named() || node.field_name_for_child(index) == Some("argument") {
                continue;
            }
            match child.kind() {
                "heredoc_body" => {
                    let range =
                        self.char_offset(child.start_byte())..self.char_offset(child.end_byte());
                    self.record_heredoc(range, quoted);
                    if !quoted {
                        self.scan_heredoc_substitutions(child, operator);
                    }
                }
                "file_redirect" | "herestring_redirect" => self.walk_nested(child),
                "heredoc_start" => {
                    let range = operator..self.char_offset(child.end_byte());
                    self.heredoc_ranges.push(range);
                }
                "heredoc_end" | "file_descriptor" => {}
                _ => self.walk(child, false, false),
            }
        }
    }

    fn scan_heredoc_substitutions(&mut self, body: Node<'_>, operator: usize) {
        let chars: Vec<char> = self.script[body.byte_range()].chars().collect();
        let (mut index, mut seen, mut line) = (0, 0, body.start_position().row + 1);
        while let Some(found) = crate::download_integrity::words::next_substitution(&chars, index) {
            line += chars[seen..found.start]
                .iter()
                .filter(|ch| **ch == '\n')
                .count();
            seen = found.start;
            if !found.closed {
                self.record_unread_heredoc(line);
                return;
            }
            self.push_substitution(line, operator, found.body);
            index = found.next;
        }
    }
}
