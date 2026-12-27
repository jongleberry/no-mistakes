use super::{plain_word, plain_word_text, word, Walker};
use crate::redirect_words::command_words;
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk_command(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let mut dynamic = false;
        let mut words = Vec::new();
        let mut subshells = Vec::new();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_assignment" {
                let mut decoded = word::decode(self, child, &mut dynamic);
                if !crate::download_integrity::words::is_assignment(&decoded.text) {
                    decoded.header = true;
                }
                words.push(decoded);
            }
        }
        for child in command_words(node) {
            if child.kind() == "subshell" {
                subshells.push(child);
            } else if !self.push_echo_backtick(child, &mut words) {
                words.push(word::decode(self, child, &mut dynamic));
            }
        }
        let unresolved = super::functions::unresolved_call(&words);
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
        if let Some(command) = self.commands.last_mut() {
            command.redirects_shell |= unresolved;
        }
        for subshell in subshells {
            self.walk(subshell, in_pipeline, pipes_to_next);
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if matches!(child.kind(), "file_redirect" | "herestring_redirect") {
                self.walk_nested(child);
            }
        }
    }

    pub(super) fn walk_declaration(
        &mut self,
        node: Node<'_>,
        in_pipeline: bool,
        pipes_to_next: bool,
    ) {
        let mut dynamic = false;
        let mut words = Vec::new();
        if let Some(keyword) = node.child(0) {
            words.push(plain_word(self.script, keyword));
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() != "comment" {
                words.push(word::decode(self, child, &mut dynamic));
            }
        }
        self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
    }

    pub(super) fn walk_case(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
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
        let mut pattern_words = Vec::new();
        let mut dynamic = false;
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if !seen_close {
                if child.kind() == ")" {
                    seen_close = true;
                    if !pattern_words.is_empty() {
                        self.push_command(node, pattern_words, dynamic, false, false);
                        pattern_words = Vec::new();
                        dynamic = false;
                    }
                } else if child.is_named() {
                    let raw = &self.script[child.byte_range()];
                    if raw.contains('$') || raw.contains('`') {
                        let mut decoded = word::decode(self, child, &mut dynamic);
                        decoded.header = true;
                        pattern_words.push(decoded);
                    } else {
                        self.walk_nested(child);
                    }
                }
                continue;
            }
            if child.is_named() {
                self.walk(child, false, false);
            }
        }
    }

    pub(super) fn walk_for(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let keyword = node
            .child(0)
            .filter(|child| child.kind() == "select")
            .map_or("for", |_| "select");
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

    pub(super) fn walk_c_for(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let line = node.start_position().row + 1;
        let body = node.child_by_field_name("body");
        let header_end = body.map_or(node.end_byte(), |b| b.start_byte());
        self.arithmetic_ranges
            .push(self.char_offset(node.start_byte())..self.char_offset(header_end));
        self.push_command(
            node,
            vec![plain_word_text("for", line)],
            false,
            in_pipeline,
            pipes_to_next,
        );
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

    fn push_echo_backtick(
        &mut self,
        child: Node<'_>,
        words: &mut Vec<crate::download_integrity::words::Word>,
    ) -> bool {
        if !self.expand_echo_backticks || child.kind() != "command_substitution" {
            return false;
        }
        let raw = &self.script[child.byte_range()];
        if !raw.starts_with('`') {
            return false;
        }
        let Some(body) = super::substitution_body(raw) else {
            return false;
        };
        let mut parsed = crate::download_integrity::words::parse(&body);
        if parsed.commands.len() != 1 {
            return false;
        }
        let inner = parsed.commands.remove(0);
        if !crate::download_integrity::words::command_at(&inner.words)
            .is_some_and(|(name, _)| matches!(name.as_str(), "echo" | "printf"))
        {
            return false;
        }
        let line = child.start_position().row + 1;
        for mut w in inner.words {
            w.line += line - 1;
            words.push(w);
        }
        self.record_substitution(child, false);
        true
    }
}
