use super::ScopeScan;
use crate::download_integrity::words::{self, Word};

pub(super) fn scan_variable_builtins(words: &[Word], scan: &mut ScopeScan) {
    let Some((name, at)) = words::command_at(words) else {
        return;
    };
    let args = &words[at + 1..];
    if matches!(name.as_str(), "test" | "[") || name == "[[" {
        for (index, word) in args.iter().enumerate() {
            if word.text == "-v" {
                if let Some(name) = args
                    .get(index + 1)
                    .and_then(|word| literal_variable_name(&word.text))
                {
                    scan.reader(name.to_string());
                }
            }
        }
    }
}

fn literal_variable_name(text: &str) -> Option<&str> {
    let mut chars = text.chars();
    if !chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
    {
        return None;
    }
    (chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')).then_some(text)
}
