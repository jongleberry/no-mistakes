use super::{word, Walker};
use tree_sitter::Node;

impl Walker<'_> {
    pub(super) fn walk(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let outer = self.shell_end;
        // A brace group shares its shell unless it runs as a pipeline stage.
        if in_pipeline || matches!(node.kind(), "subshell" | "function_definition") {
            self.shell_end = Some(self.char_offset(node.end_byte()));
        }
        if self.scoped {
            super::scoped::boundaries(self, node, in_pipeline, pipes_to_next);
        }
        match node.kind() {
            "comment" => {}
            "program" | "list" | "subshell" | "if_statement" | "elif_clause" | "else_clause"
            | "while_statement" | "do_group" => self.walk_children(node, false, false),
            "variable_assignments" => self.walk_assignments(node, in_pipeline, pipes_to_next),
            "variable_assignment" => {
                let mut dynamic = false;
                let mut word = word::decode(self, node, &mut dynamic);
                word.header = true;
                self.push_command(node, vec![word], dynamic, in_pipeline, pipes_to_next);
            }
            "test_command" => self.walk_test_command(node, in_pipeline, pipes_to_next),
            "compound_statement" => self.walk_compound(node),
            "pipeline" => self.walk_pipeline(node),
            "redirected_statement" => self.walk_redirected(node, in_pipeline, pipes_to_next),
            "negated_command" => self.walk_children(node, in_pipeline, pipes_to_next),
            "function_definition" => self.walk_function(node, in_pipeline, pipes_to_next),
            _ if self.walk_statement(node, in_pipeline, pipes_to_next) => {}
            _ => self.unsupported = true,
        }
        self.shell_end = outer;
    }

    fn walk_assignments(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let mut dynamic = false;
        let mut words = Vec::new();
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_assignment" {
                let mut word = word::decode(self, child, &mut dynamic);
                word.header = true;
                words.push(word);
            } else if child.kind() != "comment" {
                self.walk_nested(child);
            }
        }
        if !words.is_empty() {
            self.push_command(node, words, dynamic, in_pipeline, pipes_to_next);
        }
    }

    fn walk_compound(&mut self, node: Node<'_>) {
        if self.script[node.byte_range()].starts_with("((") {
            self.record_arithmetic(node);
            self.walk_nested(node);
        } else {
            self.walk_children(node, false, false);
        }
    }

    fn walk_statement(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) -> bool {
        match node.kind() {
            "command" => self.walk_command(node, in_pipeline, pipes_to_next),
            "declaration_command" | "unset_command" => {
                self.walk_declaration(node, in_pipeline, pipes_to_next);
            }
            "case_statement" => self.walk_case(node, in_pipeline, pipes_to_next),
            "for_statement" => self.walk_for(node, in_pipeline, pipes_to_next),
            "c_style_for_statement" => self.walk_c_for(node, in_pipeline, pipes_to_next),
            _ => return false,
        }
        true
    }

    fn walk_function(&mut self, node: Node<'_>, pipeline: bool, outgoing: bool) {
        // A definition does not execute its body. Anchor an isolated scope
        // while still inspecting the scripts named inside the function.
        if self.scoped {
            self.push_command(node, Vec::new(), false, false, false);
        }
        if let Some(body) = node.child_by_field_name("body") {
            let first = self.commands.len();
            self.walk(body, self.scoped && pipeline, self.scoped && outgoing);
            // The caller can capture, pipe or redirect a function's stdout.
            for command in &mut self.commands[first..] {
                command.redirected_output = true;
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if matches!(
                child.kind(),
                "file_redirect" | "herestring_redirect" | "heredoc_redirect"
            ) {
                self.walk_nested(child);
            }
        }
    }

    fn walk_redirected(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let body = node.child_by_field_name("body");
        let mut cursor = node.walk();
        let redirects: Vec<_> = node
            .named_children(&mut cursor)
            .filter(|child| Some(*child) != body && child.kind() != "comment")
            .collect();
        let heredoc_pipes = redirects.iter().any(|redirect| {
            redirect.kind() == "heredoc_redirect"
                && redirect
                    .named_children(&mut redirect.walk())
                    .any(|child| child.kind() == "pipeline")
        });
        let first = self.commands.len();
        let pipeline = in_pipeline || heredoc_pipes;
        let outgoing = pipes_to_next || heredoc_pipes;
        if let Some(body) = body {
            self.walk(body, pipeline, outgoing);
        } else if self.scoped {
            self.push_command(node, Vec::new(), false, pipeline, outgoing);
        }
        if redirects_output(node, self.script) {
            // Bash redirects only the last operand of an ungrouped && or || list.
            let start = body
                .filter(|body| body.kind() == "list")
                .and_then(|list| {
                    list.named_children(&mut list.walk())
                        .filter(|child| child.kind() != "comment")
                        .last()
                })
                .map_or(0, |last| self.char_offset(last.start_byte()));
            for command in &mut self.commands[first..] {
                command.redirected_output |= command.anchor >= start;
            }
        }
        for redirect in redirects {
            self.walk_nested(redirect);
        }
    }

    fn walk_children(&mut self, node: Node<'_>, in_pipeline: bool, pipes_to_next: bool) {
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.walk(child, in_pipeline, pipes_to_next);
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
            let first = self.commands.len();
            self.walk(child, true, index + 1 < len);
            // A group can reset the direct pipeline flags of its children.
            // Its inherited stdout still feeds the next stage.
            if index + 1 < len {
                for command in &mut self.commands[first..] {
                    command.redirected_output = true;
                }
            }
        }
    }

    pub(super) fn walk_nested(&mut self, node: Node<'_>) {
        match node.kind() {
            "command_substitution" => {
                let dquote = node.parent().is_some_and(|p| p.kind() == "string");
                self.record_substitution_quoted(node, false, dquote);
            }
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

pub(super) fn redirects_output(node: Node<'_>, source: &str) -> bool {
    node.named_children(&mut node.walk()).any(|child| {
        if child.kind() == "heredoc_redirect" {
            return redirects_output(child, source);
        }
        if child.kind() != "file_redirect" {
            return false;
        }
        let text = &source[child.byte_range()];
        text.starts_with(['>', '&']) || text.starts_with("1>")
    })
}
