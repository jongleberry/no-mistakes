use super::{env::EnvState, scan_nested_body, unanalyzable, Hit};
use crate::download_integrity::words::Word;
use crate::run_command_policy::{matcher, options::CompiledOptions};

#[expect(
    clippy::too_many_arguments,
    reason = "internal scan helper threading shared scan state"
)]
pub(super) fn try_scan_shell_c(
    name: &str,
    words: &[Word],
    dynamic: bool,
    at: usize,
    line_offset: usize,
    depth: usize,
    compiled: &CompiledOptions,
    env: &EnvState,
    hits: &mut Vec<Hit>,
) -> bool {
    let Some(operand) = script_operand(name, words, at) else {
        return false;
    };
    let op_line = operand.line + line_offset;
    if matcher::is_dynamic_word(operand, dynamic) {
        let detail = format!(
            "passes a dynamic script to `{name} -c`, which cannot be statically checked against configured command policies. Inline the literal command or run it directly."
        );
        hits.push(unanalyzable(op_line, operand.text.clone(), detail));
    } else {
        scan_nested_body(
            &operand.text,
            op_line,
            "a literal shell script",
            depth,
            compiled,
            &env.with_assignments(words, at),
            hits,
        );
    }
    true
}

/// The `-c` script the command pass reads for the shell at `words[at]`.
pub(super) fn script_operand<'a>(name: &str, words: &'a [Word], at: usize) -> Option<&'a Word> {
    if !matches!(name, "bash" | "sh" | "zsh") {
        return None;
    }
    shell_c_operand(words, at + 1)
}

fn shell_c_operand(words: &[Word], mut index: usize) -> Option<&Word> {
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "-c" || text == "--command" {
            return words.get(index + 1);
        }
        if let Some(cluster) = text.strip_prefix('-').filter(|body| !body.starts_with('-')) {
            if let Some((_, after)) = cluster.split_once('c') {
                return after.is_empty().then(|| words.get(index + 1)).flatten();
            }
        }
        if !text.starts_with('-') {
            return None;
        }
        index += 1 + usize::from(matches!(text, "-o" | "-O" | "--rcfile"));
    }
    None
}
