use crate::download_integrity::words::{self, Word};
use crate::run_command_policy::matcher;
use std::borrow::Cow;
use tree_sitter::Node;

mod file_name;
mod redirects;
mod value;

pub(super) use redirects::words as redirected;
pub(super) use value::{unescape, unescape_quoted};

/// The words of one `command` node, without its assignments and redirect targets.
pub(super) struct Words {
    pub(super) words: Vec<Word>,
    pub(super) dynamic: Vec<bool>,
    /// What Bash passes on, when the grammar shows the whole word is literal.
    values: Vec<Option<String>>,
    /// The literal file name of a word with a variable, such as `"$DIR/x.sh"`.
    file_names: Vec<Option<String>>,
    /// Safe exact source text of a word with only allowed runner variables.
    runner_operands: Vec<Option<String>>,
    /// The leading assignments and then every word, lexed as the command
    /// policies read them.
    pub(super) lexed: Vec<Word>,
    /// How many of `lexed` are leading assignments.
    pub(super) prefix: usize,
    pub(super) command_dynamic: bool,
}

impl Words {
    pub(super) fn of(node: Node<'_>, source: &str, line_offset: usize) -> Self {
        let mut out = Self {
            words: Vec::new(),
            dynamic: Vec::new(),
            values: Vec::new(),
            file_names: Vec::new(),
            runner_operands: Vec::new(),
            lexed: Vec::new(),
            prefix: 0,
            command_dynamic: false,
        };
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            if child.kind() == "variable_assignment" {
                out.lex(child, source, line_offset);
                out.prefix += 1;
            }
        }
        let mut parts: Vec<Node<'_>> = node.child_by_field_name("name").into_iter().collect();
        parts.extend(node.children_by_field_name("argument", &mut cursor));
        parts.extend(redirected(node));
        parts.sort_by_key(Node::start_byte);
        for part in parts
            .into_iter()
            .filter(|part| !names_descriptor(*part, source))
        {
            out.push(part, source, line_offset);
        }
        out
    }

    fn push(&mut self, node: Node<'_>, source: &str, line_offset: usize) {
        let (mut word, dynamic) = self.lex(node, source, line_offset);
        if dynamic {
            word.text = source[node.byte_range()].to_string();
        }
        self.words.push(word);
        self.dynamic.push(dynamic);
        self.values.push(value::of(node, source));
        let file_name = dynamic.then(|| file_name::of(node, source)).flatten();
        self.file_names.push(file_name);
        let runner = dynamic
            .then(|| super::runner_var::operand_source(node, source))
            .flatten();
        self.runner_operands.push(runner);
    }

    fn lex(&mut self, node: Node<'_>, source: &str, line_offset: usize) -> (Word, bool) {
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
                header: false,
                quotes: Default::default(),
            });
        // `<(...)` is a path Bash only makes at run time.
        let dynamic = node.kind() == "process_substitution"
            || matcher::is_dynamic_word(&word, dynamic_command);
        word.line = node.start_position().row + 1 + line_offset;
        self.command_dynamic |= dynamic_command;
        self.lexed.push(word.clone());
        (word, dynamic)
    }

    pub(super) fn text(&self, index: usize) -> Option<&str> {
        self.words.get(index).map(|word| word.text.as_str())
    }

    pub(super) fn file_name(&self, index: usize) -> Option<&str> {
        self.file_names.get(index)?.as_deref()
    }

    pub(super) fn runner_operand(&self, index: usize) -> Option<&str> {
        self.runner_operands.get(index)?.as_deref()
    }

    /// The words an `except` entry is matched against: the command at `index`
    /// has its file name in place of a path with a variable.
    pub(super) fn named(&self, index: usize) -> Cow<'_, [Word]> {
        let Some(name) = self.file_name(index) else {
            return Cow::Borrowed(&self.words);
        };
        let mut words = self.words.clone();
        words[index].text = name.to_string();
        Cow::Owned(words)
    }

    /// The text of a script argument. `text` keeps the backslashes that Bash
    /// removes, so a script is never read from it.
    pub(super) fn value(&self, index: usize) -> Option<&str> {
        self.values.get(index)?.as_deref()
    }
}

/// `{fd}` in `{fd}>log` names the variable that gets the descriptor.
fn names_descriptor(node: Node<'_>, source: &str) -> bool {
    let text = &source[node.byte_range()];
    text.starts_with('{')
        && text.ends_with('}')
        && source[node.end_byte()..].starts_with(['<', '>'])
}
