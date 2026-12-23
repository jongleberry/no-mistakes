use crate::download_integrity::words::{self, Word};
use crate::run_command_policy::matcher;
use tree_sitter::Node;

mod value;

/// The words of one `command` node, without its assignments and redirects.
pub(super) struct Words {
    pub(super) words: Vec<Word>,
    pub(super) dynamic: Vec<bool>,
    /// What Bash passes on, when the grammar shows the whole word is literal.
    values: Vec<Option<String>>,
}

impl Words {
    pub(super) fn of(node: Node<'_>, source: &str, line_offset: usize) -> Self {
        let mut out = Self {
            words: Vec::new(),
            dynamic: Vec::new(),
            values: Vec::new(),
        };
        let mut cursor = node.walk();
        let mut parts: Vec<Node<'_>> = node.child_by_field_name("name").into_iter().collect();
        parts.extend(node.children_by_field_name("argument", &mut cursor));
        for part in parts {
            out.push(part, source, line_offset);
        }
        out
    }

    fn push(&mut self, node: Node<'_>, source: &str, line_offset: usize) {
        let text = &source[node.byte_range()];
        let mut parsed = words::parse_with_quoted_variadics(text);
        let command = parsed.commands.drain(..).next();
        let dynamic_command = command.as_ref().is_some_and(|command| command.dynamic);
        let mut word = command
            .and_then(|command| command.words.into_iter().next())
            .unwrap_or(Word {
                text: String::new(),
                line: 1,
                expansion_may_split: false,
                quoted_expansion: None,
                bare_expansion: None,
                parameter_expansions: Vec::new(),
            });
        // `<(...)` is a path Bash only makes at run time.
        let dynamic = node.kind() == "process_substitution"
            || matcher::is_dynamic_word(&word, dynamic_command);
        if dynamic {
            word.text = text.to_string();
        }
        word.line = node.start_position().row + 1 + line_offset;
        self.words.push(word);
        self.dynamic.push(dynamic);
        self.values.push(value::of(node, source));
    }

    pub(super) fn text(&self, index: usize) -> Option<&str> {
        self.words.get(index).map(|word| word.text.as_str())
    }

    /// The text of a script argument. The word lexer cuts a double-quoted
    /// string at `\"`, so a script is never read from `text`.
    pub(super) fn value(&self, index: usize) -> Option<&str> {
        self.values.get(index)?.as_deref()
    }
}
