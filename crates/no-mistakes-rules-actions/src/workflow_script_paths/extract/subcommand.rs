use super::super::bun_input;
use super::options::SUBCMD_VAL_FLAGS;
use super::{first_script_arg, Word};

pub(super) fn unwrap_subcommand_runner(words: &[Word], start: usize) -> Option<&Word> {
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
        if text == "run" {
            return first_script_arg(words, idx + 1, SUBCMD_VAL_FLAGS, &["-e", "--eval"]);
        }
        return Some(word);
    }
    None
}

use super::ScriptArg;

pub(super) fn bun(words: &[Word]) -> Option<ScriptArg<'_>> {
    match bun_input(words.iter().map(|word| word.text.as_str())) {
        Err(index) => Some(ScriptArg::Unsupported(&words[index])),
        Ok(input) => {
            let input = input?;
            let target = &words[input.index];
            let cwd = input.cwd.map(|(index, raw)| (&words[index], raw));
            let additional = input
                .additional
                .into_iter()
                .map(|index| &words[index])
                .collect();
            let unsupported = input.unsupported.map(|index| &words[index]);
            Some(ScriptArg::BunPath(target, cwd, additional, unsupported))
        }
    }
}
