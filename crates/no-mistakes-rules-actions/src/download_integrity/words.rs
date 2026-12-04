use std::ops::Range;

#[derive(PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub line: usize,
    /// An expansion may yield zero or multiple fields in the selected scan mode.
    pub expansion_may_split: bool,
    pub quoted_expansion: Option<(usize, usize)>,
    /// The first simple reference outside quotes, as (byte offset, byte length).
    pub bare_expansion: Option<(usize, usize)>,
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
    /// Nested bodies as `(line, char_start, body)` in the parent script.
    pub substitutions: Vec<(usize, usize, String)>,
    pub(super) skip_lines: Vec<usize>,
    // Character offsets in the unmodified shell source.
    pub heredoc_ranges: Vec<Range<usize>>,
    pub heredoc_bodies: Vec<HeredocBody>,
}

pub fn parse(script: &str) -> Parse {
    parse_ordered(script, false, false)
}

pub fn parse_ordered(script: &str, strict: bool, collect_skips: bool) -> Parse {
    scan::run(script, strict, collect_skips, false)
}

pub fn parse_with_quoted_variadics(script: &str) -> Parse {
    scan::run(script, false, false, true)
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

fn flush_word(
    word: &mut String,
    current: &mut Command,
    word_line: usize,
    quoted: bool,
    expansion_may_split: &mut bool,
    quoted_expansion: &mut Option<(usize, usize)>,
    bare_expansion: &mut Option<(usize, usize)>,
) {
    let expansion_may_split = std::mem::take(expansion_may_split);
    let quoted_expansion = quoted_expansion.take();
    let bare_expansion = bare_expansion.take();
    if quoted || !word.is_empty() {
        current.words.push(Word {
            text: std::mem::take(word),
            line: word_line,
            expansion_may_split,
            quoted_expansion,
            bare_expansion,
        });
    }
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
