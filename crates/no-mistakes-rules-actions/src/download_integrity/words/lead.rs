use super::{basename, is_assignment, Word};
use crate::launchers::{launcher, Step};

/// Words that may stand before a command's name.
pub const LEADING: &[&str] = &[
    "!", "{", "(", "if", "elif", "then", "else", "do", "while", "until", "time", "exec", "command",
    "nohup",
];

/// A folder that `env -C` or `sudo -D` moves to, and the word that names it.
pub type Folder<'a> = (&'a Word, &'a str);

pub(super) fn command_at(words: &[Word]) -> Option<(String, usize)> {
    read(words, &mut Vec::new())
}

pub(super) fn folders(words: &[Word]) -> Vec<Folder<'_>> {
    let mut folders = Vec::new();
    read(words, &mut folders);
    folders
}

fn read<'a>(words: &'a [Word], folders: &mut Vec<Folder<'a>>) -> Option<(String, usize)> {
    let mut index = 0;
    while index < words.len() {
        if words[index].header {
            index += 1;
            continue;
        }
        if words[index].text.is_empty() {
            return None;
        }
        let text = unwrap_group(&words[index].text);
        if text.is_empty()
            || is_assignment(&words[index].text)
            || is_assignment(text)
            || LEADING.contains(&text)
        {
            index += 1;
            continue;
        }
        if matches!(text, "sudo" | "xargs" | "env") {
            index = skip_options(text, words, index + 1, folders);
            continue;
        }
        return Some((basename(text), index));
    }
    None
}

fn unwrap_group(text: &str) -> &str {
    text.trim_start_matches(['(', '{'])
        .trim_end_matches([')', '}'])
}

/// Past the options of the launcher `name` and their values. An option it is
/// not known to take is one word.
pub(super) fn skip_options<'a>(
    name: &str,
    words: &'a [Word],
    mut index: usize,
    folders: &mut Vec<Folder<'a>>,
) -> usize {
    let options = launcher(name);
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if !text.starts_with('-') && !is_assignment(text) {
            break;
        }
        let length = match options.as_ref().map(|options| options.step(text)) {
            Some(Step::Option(length)) => length,
            _ => 1,
        };
        let value = words.get(index + 1).filter(|_| length > 1);
        let next = value.map(|value| value.text.as_str());
        if let Some(folder) = options.as_ref().and_then(|it| it.folder(text, next)) {
            folders.push((value.unwrap_or(word), folder));
        }
        index += length;
    }
    index
}
