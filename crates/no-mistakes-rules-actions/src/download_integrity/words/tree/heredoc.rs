use super::Walker;
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk_heredoc(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        let quoted = children.iter().any(|child| {
            child.kind() == "heredoc_start"
                && self.script[child.byte_range()].contains(['\'', '"', '\\'])
        });
        let operator = self.char_offset(node.start_byte());
        let strip_tabs = self.script[node.byte_range()]
            .trim_start_matches(|ch: char| ch.is_ascii_digit())
            .starts_with("<<-");
        for child in children {
            if child.kind() == "heredoc_body" {
                let range =
                    self.char_offset(child.start_byte())..self.char_offset(child.end_byte());
                self.record_heredoc(range, quoted);
                if !quoted {
                    if !strip_tabs && child.named_child_count() > 0 {
                        self.walk_nested(child);
                    } else {
                        self.scan_heredoc_substitutions(child, operator);
                    }
                }
            } else if matches!(
                child.kind(),
                "file_redirect" | "herestring_redirect" | "heredoc_redirect"
            ) {
                self.walk_nested(child);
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
