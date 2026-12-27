//! The URLs a `wget` input-file option reads from `<(echo URL)`. Other list
//! commands print what the script does not show, so they are not judged.

use super::super::{url, verify, words, words::Word};
use super::{Hit, Walk};

impl Walk<'_> {
    /// Judge the listed URLs of a directly named downloader in a Bourne script.
    pub(super) fn listed_downloads(
        &mut self,
        command: &str,
        args: &[Word],
        indirect_command: bool,
        line_offset: usize,
    ) {
        if !self.dialect.reads_bourne_forms() || indirect_command {
            return;
        }
        for (url, line) in listed_urls(command, args) {
            self.open_window();
            self.hits.push(Hit {
                url,
                line: line + line_offset,
                command: command.to_owned(),
                unanalyzable: false,
                indirect_command: false,
                uncertain_stdout: false,
                too_deep: false,
                dropped: false,
            });
        }
    }
}

/// `(url, line)` for each literal URL, with `line` counted as `args` are.
fn listed_urls(command: &str, args: &[Word]) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    if command != "wget" {
        return out;
    }
    let mut words = args.iter();
    while let Some(word) = words.next() {
        if word.text == "--" {
            break;
        }
        let Some(attached) = input_file_value(&word.text) else {
            continue;
        };
        let (word, value) = if attached.is_empty() {
            match words.next() {
                Some(next) => (next, next.text.as_str()),
                None => break,
            }
        } else {
            (word, attached)
        };
        let body = value
            .strip_prefix("<(")
            .and_then(|rest| rest.strip_suffix(')'));
        if let Some(body) = body {
            out.extend(printed(body).map(|(url, line)| (url, word.line + line - 1)));
        }
    }
    out
}

/// The value attached to an input-file option, empty when it is the next word.
fn input_file_value(token: &str) -> Option<&str> {
    if let Some(long) = token.strip_prefix("--") {
        let rest = long.strip_prefix("input-file")?;
        return if rest.is_empty() {
            Some("")
        } else {
            rest.strip_prefix('=')
        };
    }
    let (flags, value) = token.strip_prefix('-')?.split_once('i')?;
    let flags_only = flags.chars().all(|flag| {
        flag.is_ascii_alphabetic() && !verify::takes_url_slot("wget", &format!("-{flag}"))
    });
    flags_only.then_some(value)
}

/// The URLs a lone `echo` or `printf` prints as literal text.
fn printed(body: &str) -> impl Iterator<Item = (String, usize)> {
    let mut commands = words::parse_bourne_ordered(body, false, false).commands;
    let command = (commands.len() == 1).then(|| commands.remove(0));
    let args = command.and_then(|command| {
        let (name, at) = words::command_at(&command.words)?;
        matches!(name.as_str(), "echo" | "printf").then(|| command.words[at + 1..].to_vec())
    });
    args.unwrap_or_default().into_iter().flat_map(|word| {
        word.text
            .replace("\\n", " ")
            .split_whitespace()
            .filter(|text| url::http_url(text).is_some_and(|url| !url.checksum))
            .map(|text| (text.to_owned(), word.line))
            .collect::<Vec<_>>()
    })
}
