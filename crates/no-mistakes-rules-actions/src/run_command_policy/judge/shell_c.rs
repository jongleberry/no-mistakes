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
    shell_c_operand(name, words, at + 1)
}

/// The shell runs the first word after its options, when one of them holds `c`.
fn shell_c_operand<'a>(name: &str, words: &'a [Word], mut index: usize) -> Option<&'a Word> {
    let mut command = false;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        match text {
            "-" | "--" => return command.then(|| words.get(index + 1)).flatten(),
            "--command" => command = true,
            "--rcfile" | "--init-file" => index += 1,
            _ if text.starts_with("--") => {}
            _ if text.len() > 1 && text.starts_with(['-', '+']) => {
                command |= text.starts_with('-') && flags(name, text).contains('c');
                index += option_names(name, text);
            }
            _ => return command.then_some(word),
        }
        index += 1;
    }
    None
}

/// The flag letters of a cluster. zsh reads the rest of one after `o` as the
/// option name.
fn flags<'a>(name: &str, cluster: &'a str) -> &'a str {
    match cluster.find('o').filter(|_| name == "zsh") {
        Some(at) => &cluster[..at],
        None => cluster,
    }
}

/// How many of the next words name options for this cluster.
fn option_names(name: &str, cluster: &str) -> usize {
    if name == "zsh" {
        return usize::from(cluster.ends_with('o'));
    }
    cluster.matches(['o', 'O']).count()
}
