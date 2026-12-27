use super::super::flags::basename;
use super::super::publish::lead;
use super::super::shell::Word;

fn dynamic_command_start(script: &str) -> bool {
    let Some(first) = script.split_whitespace().next() else {
        return false;
    };
    first.contains('$') || first.contains('`') || first.contains("${{")
}

pub(in super::super) fn opaque_shell_operand(
    words: &[Word],
    index: usize,
) -> Option<(usize, String)> {
    let name = basename(lead::command_text(words.get(index)?.text.as_str()));
    if name == "eval" {
        let operand = words.get(index + 1)?;
        return (operand.dynamic || dynamic_command_start(&operand.text))
            .then(|| (operand.line, operand.text.clone()));
    }
    if !matches!(name, "bash" | "sh" | "zsh") {
        return None;
    }
    let mut at = index + 1;
    while let Some(flag) = words.get(at) {
        let text = flag.text.as_str();
        if text == "-c" || text == "--command" {
            let operand = words.get(at + 1)?;
            return (operand.dynamic || dynamic_command_start(&operand.text))
                .then(|| (operand.line, operand.text.clone()));
        }
        if let Some(cluster) = text.strip_prefix('-').filter(|body| !body.starts_with('-')) {
            if let Some((_, after)) = cluster.split_once('c') {
                if !after.is_empty() {
                    return Some((flag.line, flag.text.clone()));
                }
                let operand = words.get(at + 1)?;
                return (operand.dynamic || dynamic_command_start(&operand.text))
                    .then(|| (operand.line, operand.text.clone()));
            }
        }
        if !text.starts_with('-') {
            return None;
        }
        at += if matches!(text, "-o" | "--rcfile" | "-O") {
            2
        } else {
            1
        };
    }
    None
}
