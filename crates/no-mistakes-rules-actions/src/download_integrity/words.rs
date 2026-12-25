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
    /// Part of a function definition's header, `name()` or `function name`,
    /// or of a `case` pattern: it runs nothing.
    pub header: bool,
    pub quotes: ScriptQuotes,
}

impl Word {
    /// The script a shell receives when it is handed this word to run. `text`
    /// keeps the backslashes that Bash removes inside `"…"`, except in words
    /// read along with their nested commands, which already lack them. They are
    /// removed here only when the word holds a `\"`.
    pub fn script(&self) -> Cow<'_, str> {
        if !self.quotes.escaped() {
            return Cow::Borrowed(&self.text);
        }
        let chars: Vec<char> = self.text.chars().collect();
        Cow::Owned(shell_syntax::unescape_quoted(&chars))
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

pub struct Command {
    // The preceding separator's character offset plus one, or zero at script start.
    // On the tree path, this is the command's own start offset.
    pub anchor: usize,
    pub dynamic: bool,
    pub pipeline: bool,
    pub pipes_to_next: bool,
    pub words: Vec<Word>,
}

mod dialect;
pub(super) use dialect::Dialect;
mod expansion;
mod heredoc_body;
pub use heredoc_body::next_substitution;
mod scan;
pub(crate) use scan::case_patterns;
mod script_quotes;
pub use script_quotes::ScriptQuotes;
mod shell_syntax;
mod tree;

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
    pub(super) process_substitutions: Vec<usize>,
    pub(super) skip_lines: Vec<usize>,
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

/// Reads a Bourne shell script via `tree-sitter-bash`, falling back to
/// `parse_ordered` on unclosed GitHub expressions, syntax errors, or unknown
/// statement node kinds. On the tree path, `strict`/`collect_skips` do not apply
/// (`skip_lines` and `arithmetic_ranges` stay empty), `Command::anchor` is the
/// command start, substitution offsets point at `$(`, `` ` ``, `<(`, or `>(`
/// (at `<<` for one in a here-document), and `heredoc_ranges` cover the body only.
pub(crate) fn parse_bourne_ordered(script: &str, strict: bool, collect_skips: bool) -> Parse {
    tree::parse_ordered(script, strict, collect_skips)
}

/// `parse_ordered` for a rule that also reads nested commands.
pub(super) fn parse_step(
    script: &str,
    dialect: Dialect,
    strict: bool,
    collect_skips: bool,
) -> Parse {
    scan::run(script, strict, collect_skips, false, dialect)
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
        commands.push(std::mem::replace(
            current,
            Command {
                anchor,
                dynamic: false,
                pipeline: false,
                pipes_to_next: false,
                words: Vec::new(),
            },
        ));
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

pub(super) fn is_downloader(name: &str, helpers: &[String]) -> bool {
    name == "curl" || name == "wget" || helpers.iter().any(|helper| helper == name)
}
