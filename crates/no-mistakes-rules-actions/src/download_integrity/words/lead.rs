use super::{basename, is_assignment, Word};
use crate::launchers::{launcher, Step};

const LEADING: &[&str] = &[
    "!", "{", "(", "if", "elif", "then", "else", "do", "while", "until", "time", "exec", "command",
    "nohup",
];

pub(super) fn command_at(words: &[Word]) -> Option<(String, usize)> {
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
            index = skip_options(text, words, index + 1);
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
fn skip_options(name: &str, words: &[Word], mut index: usize) -> usize {
    let options = launcher(name);
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if !text.starts_with('-') && !is_assignment(text) {
            break;
        }
        index += match options.as_ref().map(|options| options.step(text)) {
            Some(Step::Option(length)) => length,
            _ => 1,
        };
    }
    index
}
