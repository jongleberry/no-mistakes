use crate::download_integrity::words::{self, is_assignment, Word};

pub(super) fn environment_uncertain(words: &[Word], at: usize) -> bool {
    let leading = &words[..at];
    leading
        .iter()
        .enumerate()
        .any(|(index, word)| match words::basename(&word.text).as_str() {
            "env" => env_resets(&leading[index + 1..at]),
            "sudo" => !sudo_preserves_env(&leading[index + 1..at]),
            "nohup" | "xargs" => true,
            _ => false,
        })
}

fn env_resets(words: &[Word]) -> bool {
    for word in words {
        let text = word.text.as_str();
        if text == "--" || is_assignment(text) || !text.starts_with('-') {
            break;
        }
        if matches!(text, "-i" | "--ignore-environment" | "-u" | "--unset")
            || text.starts_with("--unset=")
        {
            return true;
        }
    }
    false
}

fn sudo_preserves_env(words: &[Word]) -> bool {
    words
        .iter()
        .any(|word| matches!(word.text.as_str(), "-E" | "--preserve-env"))
}
