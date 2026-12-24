use std::ops::Range;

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
    /// Part of a function definition's header, `name()` or `function name`:
    /// it declares a name and runs nothing.
    pub header: bool,
}

pub struct Command {
    // The preceding separator's character offset plus one, or zero at script start.
    pub anchor: usize,
    pub dynamic: bool,
    pub pipeline: bool,
    pub pipes_to_next: bool,
    pub words: Vec<Word>,
}

mod expansion;
mod heredoc_body;
pub use heredoc_body::next_substitution;
mod scan;
mod shell_syntax;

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
    scan::run(script, strict, collect_skips, false, Dialect::Plain)
}

/// How a step's shell reads its script, for a rule that follows nested commands.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Dialect {
    /// Not a step of that rule: [`parse`] and [`parse_ordered`] record `$(...)`
    /// and backtick bodies for their callers, whatever the shell.
    Plain,
    Bourne,
    /// No `shell` on a runner that is not known, so it is `bash` or PowerShell:
    /// `$(...)` and `-c` scripts run in both and are judged, backticks are not.
    AnyRunner,
    /// A `shell` from an expression. Backticks, `$(...)` and `-c` scripts are
    /// not judged.
    Unknown,
    /// `$(...)` and `-c` scripts are judged. A backtick is an escape, and none
    /// of the Bourne forms is read.
    PowerShell,
    /// Any other shell, such as `python` or `cmd`. Nothing nested is judged.
    Other,
}

impl Dialect {
    /// Escapes, `<(...)`, and the list a `wget` reads from one.
    pub(super) fn reads_bourne_forms(self) -> bool {
        matches!(self, Self::Bourne | Self::AnyRunner | Self::Unknown)
    }

    pub(super) fn reads_backticks(self) -> bool {
        matches!(self, Self::Plain | Self::Bourne)
    }

    /// `$(...)` bodies and `-c` scripts.
    pub(super) fn reads_substitutions(self) -> bool {
        matches!(
            self,
            Self::Plain | Self::Bourne | Self::AnyRunner | Self::PowerShell
        )
    }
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
    scan::run(script, false, false, true, Dialect::Plain)
}

pub fn expansion_char_end(chars: &[char], start: usize) -> usize {
    let mut word = String::new();
    let mut line = 1;
    expansion::take_expansion(chars, start, &mut word, &mut line).0
}

fn skip_arithmetic(chars: &[char], mut index: usize, line: &mut usize) -> usize {
    index += 2;
    let mut depth = 2i32;
    while index < chars.len() && depth > 0 {
        let ch = chars[index];
        if ch == '\n' {
            *line += 1;
        }
        if ch == '(' {
            depth += 1;
        } else if ch == ')' {
            depth -= 1;
        }
        index += 1;
    }
    index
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

mod lead;

pub fn command_at(words: &[Word]) -> Option<(String, usize)> {
    lead::command_at(words)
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
