use std::{borrow::Cow, ops::Range};

#[derive(Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub line: usize,
    /// An expansion may yield zero or multiple fields in the selected scan mode.
    pub expansion_may_split: bool,
    pub quoted_expansion: Option<(usize, usize)>,
    /// The first simple reference outside quotes, as (byte offset, byte length).
    pub bare_expansion: Option<(usize, usize)>,
    pub parameter_expansions: Vec<(usize, usize)>,
    /// A function header or `case` pattern runs nothing.
    pub header: bool,
    pub quotes: ScriptQuotes,
}

impl Word {
    /// The script a shell receives when it is handed this word to run. `text`
    /// keeps the backslashes that Bash removes inside `"…"`, except in words
    /// read along with their nested commands, which already lack them. They are
    /// removed here only when the word holds a `\"`.
    pub fn script(&self) -> Cow<'_, str> {
        self.quotes.unescape(&self.text)
    }

    /// Every expansion in this script sits between its own `\"` quotes, as in
    /// `sh -c "echo \"$X\""`: the commands it runs can still be read.
    pub fn script_commands_are_written(&self) -> bool {
        self.quotes.holds_every_expansion()
    }

    /// The word holds a `\"`. A script with one that also expands something
    /// outside its quotes is reported as dynamic and judged all the same.
    pub fn holds_escaped_quotes(&self) -> bool {
        self.quotes.escaped()
    }
}

#[derive(Default)]
pub struct Command {
    // Character offset after the separator (scanner) or at command start (tree).
    pub anchor: usize,
    /// Exclusive end, in character offsets, of the enclosing child shell or function definition.
    pub shell_end: Option<usize>,
    pub dynamic: bool,
    pub pipeline: bool,
    pub pipes_to_next: bool,
    pub redirected_output: bool,
    /// This command changes stdout for subsequent commands in its shell.
    pub redirects_shell: bool,
    /// The word scanner saw `&&`, `||`, `|` or `|&` after this command.
    pub joins_next: bool,
    /// The word scanner removed a redirection from the command words.
    pub redirected: bool,
    pub words: Vec<Word>,
}

mod dialect;
pub use dialect::Dialect;
mod expansion;
mod heredoc_body;
pub use heredoc_body::next_substitution;
mod scan;
pub use scan::case_patterns;
mod script_quotes;
pub use script_quotes::ScriptQuotes;
mod shell_syntax;
mod tree;
pub use tree::scoped_commands;

pub struct HeredocBody {
    pub range: Range<usize>,
    pub quoted: bool,
}

pub struct Parse {
    pub commands: Vec<Command>,
    pub unterminated_heredoc: bool,
    pub unterminated_quote: bool,
    pub unterminated_substitution: bool,
    /// Nested bodies as `(line, char_start, body)` in the parent script. For a
    /// here-document substitution, `char_start` is the `<<` operator's offset.
    pub substitutions: Vec<(usize, usize, String)>,
    /// The `char_start` of each of those that is `<(...)` or `>(...)`.
    pub process_substitutions: Vec<usize>,
    pub skip_lines: Vec<usize>,
    // Character offsets in the unmodified shell source.
    pub heredoc_ranges: Vec<Range<usize>>,
    pub heredoc_bodies: Vec<HeredocBody>,
    pub arithmetic_ranges: Vec<Range<usize>>,
    /// Line of a substitution in an unquoted here-document that never closes,
    /// so its commands are not in `substitutions`.
    pub unread_heredoc_substitution: Option<usize>,
}

pub fn parse(script: &str) -> Parse {
    parse_ordered(script, false, false)
}

pub fn parse_ordered(script: &str, strict: bool, collect_skips: bool) -> Parse {
    let dialect = Dialect::Plain { literal: false };
    scan::run(script, strict, collect_skips, false, dialect)
}

/// Parses a Bourne script via `tree-sitter-bash`, falling back on errors.
pub fn parse_bourne_ordered(script: &str, strict: bool, collect_skips: bool) -> Parse {
    tree::parse_ordered(script, strict, collect_skips)
}

pub fn parse_bourne_variadics(script: &str) -> Parse {
    tree::parse_variadics(script)
}

pub fn try_parse_bourne_variadics(script: &str) -> Option<Parse> {
    tree::try_parse_variadics(script)
}

/// `parse_ordered` for a rule that also reads nested commands.
pub fn parse_step(script: &str, dialect: Dialect, strict: bool, skips: bool) -> Parse {
    if dialect == Dialect::Bourne {
        tree::parse_step_bourne(script, strict, skips)
    } else {
        scan::run(script, strict, skips, false, dialect)
    }
}

pub fn parse_with_quoted_variadics(script: &str) -> Parse {
    parse_variadics_step(script, false)
}

/// `literal`: the step's shell is not a Bourne one, so `\` escapes no quote.
pub fn parse_variadics_step(script: &str, literal: bool) -> Parse {
    scan::run(script, false, false, true, Dialect::Plain { literal })
}

pub fn expansion_char_end(chars: &[char], start: usize) -> usize {
    let mut word = String::new();
    let mut line = 1;
    expansion::take_expansion(chars, start, &mut word, &mut line).0
}

fn push_char(word: &mut String, word_line: &mut usize, line: usize, ch: char) {
    if word.is_empty() {
        *word_line = line;
    }
    word.push(ch);
}

fn flush_command(current: &mut Command, commands: &mut Vec<Command>, wordless: bool) {
    if wordless || current.dynamic || !current.words.is_empty() {
        let anchor = current.anchor;
        current.redirects_shell = current.redirected_output
            && matches!(current.words.as_slice(), [word] if word.text == "exec");
        commands.push(std::mem::take(current));
        current.anchor = anchor;
    }
}

pub mod lead;

pub fn command_at(words: &[Word]) -> Option<(String, usize)> {
    lead::command_at(words)
}

/// The folders that `env -C` and `sudo -D` move to before the command.
pub fn command_folders(words: &[Word]) -> Vec<lead::Folder<'_>> {
    lead::folders(words)
}

/// The index past the options of the launcher `name` and their values, which
/// start at `index`.
pub fn skip_options(name: &str, words: &[Word], index: usize) -> usize {
    lead::skip_options(name, words, index, &mut Vec::new())
}

pub fn is_assignment(text: &str) -> bool {
    let Some((name, _)) = text.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

pub fn basename(text: &str) -> String {
    text.rsplit(['/', '\\']).next().unwrap_or(text).to_string()
}

pub fn is_downloader(name: &str, helpers: &[String]) -> bool {
    name == "curl" || name == "wget" || helpers.iter().any(|helper| helper == name)
}

pub use scan::skip_comment;
