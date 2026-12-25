use super::{plain_word, plain_word_text, word, Walker};
use crate::gh_api_shell::redirect_words::command_words;
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        match node.kind() {
            "comment" => {}
            "command_substitution" => self.record_substitution(node, false),
            "process_substitution" => self.record_substitution(node, true),
            "heredoc_redirect" => self.walk_heredoc(node),
            "pipeline" => self.walk_pipeline(node),
            "command" => self.walk_command(node, in_pipeline, pipes_to_next),
            "declaration_command" | "unset_command" => {
                self.walk_declaration(node, in_pipeline, pipes_to_next);
            }
            "function_definition" => {
                if let Some(body) = node.child_by_field_name("body") {
                    self.walk(body, false, false);
                }
            }
            "case_statement" => self.walk_case(node, in_pipeline, pipes_to_next),
            "for_statement" | "select_statement" => self.walk_for(node, in_pipeline, pipes_to_next),
            "c_style_for_statement" => self.walk_c_for(node, in_pipeline, pipes_to_next),
            "redirected_statement" => {
                if let Some(body) = node.child_by_field_name("body") {
                    self.walk(body, in_pipeline, pipes_to_next);
                }
                let mut cursor = node.walk();
                for redirect in node.children_by_field_name("redirect", &mut cursor) {
                    self.walk_nested(redirect);
                }
            }
            "negated_command" => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.walk(child, in_pipeline, pipes_to_next);
                }
            }
            "variable_assignment" | "arithmetic_expansion" | "test_command" => {
                self.walk_nested(node);
            }
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.walk(child, false, false);
                }
            }
        }
    }

    fn walk_pipeline(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        let children: Vec<_> = node
            .named_children(&mut cursor)
            .filter(|child| child.kind() != "comment")
            .collect();
        let len = children.len();
        for (index, child) in children.into_iter().enumerate() {
            self.walk(child, true, index + 1 < len);
        }
    }

    fn walk_command(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let mut dynamic = false;
        let words = command_words(node)
            .into_iter()
            .map(|child| word::decode(self, child, &mut dynamic))
            .collect();
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if matches!(
                child.kind(),
                "variable_assignment" | "file_redirect" | "herestring_redirect"
            ) {
                self.walk_nested(child);
            }
        }
    }

    fn walk_declaration(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let mut dynamic = false;
        let mut words = Vec::new();
        if let Some(keyword) = node.child(0) {
            words.push(plain_word(self.script, keyword));
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if matches!(
                child.kind(),
                "file_redirect" | "herestring_redirect" | "heredoc_redirect"
            ) {
                self.walk_nested(child);
            } else if child.kind() != "comment" {
                words.push(word::decode(self, child, &mut dynamic));
            }
        }
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
    }

    fn walk_case(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let mut dynamic = false;
        let line = node.start_position().row + 1;
        let mut words = vec![plain_word_text("case", line)];
        if let Some(value) = node.child_by_field_name("value") {
            words.push(word::decode(self, value, &mut dynamic));
        }
        words.push(plain_word_text("in", line));
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "case_item" {
                self.walk_case_item(child);
            }
        }
    }

    fn walk_case_item(&mut self, node: Node<'_>) {
        let mut seen_close = false;
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if !seen_close {
                seen_close = child.kind() == ")";
                continue;
            }
            if child.is_named() {
                self.walk(child, false, false);
            }
        }
    }

    fn walk_for(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let keyword = if node.kind() == "select_statement" {
            "select"
        } else {
            "for"
        };
        let line = node.start_position().row + 1;
        let mut dynamic = false;
        let mut words = vec![plain_word_text(keyword, line)];
        if let Some(variable) = node.child_by_field_name("variable") {
            words.push(word::decode(self, variable, &mut dynamic));
        }
        let mut cursor = node.walk();
        let values: Vec<_> = node.children_by_field_name("value", &mut cursor).collect();
        if !values.is_empty() {
            words.push(plain_word_text("in", line));
            for value in values {
                words.push(word::decode(self, value, &mut dynamic));
            }
        }
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
        if let Some(body) = node.child_by_field_name("body") {
            self.walk(body, false, false);
        }
    }

    fn walk_c_for(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let line = node.start_position().row + 1;
        self.push_command(
            node,
            vec![plain_word_text("for", line)],
            false,
            in_pipeline,
            pipes_to_next,
        );
        let body = node.child_by_field_name("body");
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if body != Some(child) {
                self.walk_nested(child);
            }
        }
        if let Some(body) = body {
            self.walk(body, false, false);
        }
    }

    fn walk_heredoc(&mut self, node: Node<'_>) {
        let mut cursor = node.walk();
        let children: Vec<_> = node.named_children(&mut cursor).collect();
        let quoted = children.iter().any(|child| {
            child.kind() == "heredoc_start"
                && self.script[child.byte_range()].contains(['\'', '"', '\\'])
        });
        for child in children {
            if child.kind() == "heredoc_body" {
                let range =
                    self.char_offset(child.start_byte())..self.char_offset(child.end_byte());
                self.record_heredoc(range, quoted);
                if !quoted {
                    self.walk_nested(child);
                }
            } else if matches!(
                child.kind(),
                "file_redirect" | "herestring_redirect" | "heredoc_redirect"
            ) {
                self.walk_nested(child);
            }
        }
    }

    pub(super) fn walk_nested(&mut self, node: Node<'_>) {
        match node.kind() {
            "command_substitution" => self.record_substitution(node, false),
            "process_substitution" => self.record_substitution(node, true),
            "heredoc_redirect" => self.walk_heredoc(node),
            _ => {
                let mut cursor = node.walk();
                for child in node.named_children(&mut cursor) {
                    self.walk_nested(child);
                }
            }
        }
    }
}
