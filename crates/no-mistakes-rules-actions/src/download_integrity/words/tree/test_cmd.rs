use super::{plain_word_text, word, Walker};
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk_test_command(
        &mut self,
        node: Node<'_>,
        in_pipeline: bool,
        pipes_to_next: bool,
    ) {
        let mut words = Vec::new();
        let mut dynamic = false;
        self.collect_test_words(node, &mut words, &mut dynamic);
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
    }

    fn collect_test_words(
        &mut self,
        node: Node<'_>,
        words: &mut Vec<crate::download_integrity::words::Word>,
        dynamic: &mut bool,
    ) {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "comment" {
                continue;
            }
            if matches!(
                child.kind(),
                "test_command"
                    | "binary_expression"
                    | "unary_expression"
                    | "negated_expression"
                    | "parenthesized_expression"
                    | "postfix_expression"
                    | "list"
            ) {
                self.collect_test_words(child, words, dynamic);
            } else if child.is_named() {
                words.push(word::decode(self, child, dynamic));
            } else {
                let text = &self.script[child.byte_range()];
                if !text.trim().is_empty() {
                    words.push(plain_word_text(text, child.start_position().row + 1));
                }
            }
        }
    }
}
