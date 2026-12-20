use super::super::bun_input;
use super::options::SUBCMD_VAL_FLAGS;
use super::{first_script_arg, Word};

pub(super) fn unwrap_subcommand_runner<'a>(
    name: &str,
    words: &'a [Word],
    start: usize,
) -> Option<&'a Word> {
    let mut idx = start;
    while let Some(word) = words.get(idx) {
        let text = word.text.as_str();
        if text == "--" {
            return words.get(idx + 1);
        }
        if matches!(text, "-e" | "--eval") {
            return None;
        }
        if text.starts_with('-') {
            idx += 1 + usize::from(matches!(text, "--cwd" | "--config" | "-c" | "--env-file"));
            continue;
        }
        if name == "bun" && matches!(text, "test" | "lint" | "fmt" | "build") {
            return bun_input(words[idx + 1..].iter().map(|word| word.text.as_str()))
                .and_then(|offset| words.get(idx + 1 + offset));
        }
        if text == "run" || (name == "bun" && text == "x") {
            return first_script_arg(words, idx + 1, SUBCMD_VAL_FLAGS, &["-e", "--eval"]);
        }
        return Some(word);
    }
    None
}
