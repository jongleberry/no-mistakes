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
    let Some(script) = shell_script(name, words, at) else {
        return false;
    };
    let operand = script.operand;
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
    !script.judge_shell
}

/// The `-c` script the command pass reads for the shell at `words[at]`.
pub(super) fn script_operand<'a>(name: &str, words: &'a [Word], at: usize) -> Option<&'a Word> {
    shell_script(name, words, at).map(|script| script.operand)
}

struct ShellScript<'a> {
    operand: &'a Word,
    /// An option begins with `+`, or names its value in a later word in a way
    /// other than a lone `-o`, `-O` or `--rcfile`, as in `-euo pipefail`. The
    /// shell's own entry still judges those options.
    judge_shell: bool,
}

/// The shell runs the first word after its options, when one of them holds `c`.
fn shell_script<'a>(name: &str, words: &'a [Word], at: usize) -> Option<ShellScript<'a>> {
    if !matches!(name, "bash" | "sh" | "zsh") {
        return None;
    }
    let (mut index, mut command, mut judge_shell) = (at + 1, false, false);
    let mut short = false;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        match text {
            "-" | "--" => {
                index += 1;
                break;
            }
            _ if rejects(name, text, short) => return None,
            "--command" => command = true,
            "--rcfile" => index += 1,
            "--init-file" => {
                index += 1;
                judge_shell = true;
            }
            _ if text.starts_with("--") => {}
            _ if text.len() > 1 && text.starts_with(['-', '+']) => {
                short = true;
                command |= text.starts_with('-') && flags(name, text).contains('c');
                let values = option_names(name, text);
                let lone = matches!(text, "-o" | "-O");
                judge_shell |= text.starts_with('+') || (values > 0 && !lone);
                index += values;
            }
            _ => break,
        }
        index += 1;
    }
    let operand = words.get(index).filter(|_| command)?;
    Some(ShellScript {
        operand,
        judge_shell,
    })
}

/// The shell stops with a usage error on this long option and runs nothing:
/// Bash takes long options only before the short ones, and zsh has none of
/// Bash's own.
fn rejects(name: &str, text: &str, short: bool) -> bool {
    match name {
        "zsh" => matches!(
            text,
            "--rcfile" | "--init-file" | "--norc" | "--noprofile" | "--posix"
        ),
        _ => short && text.len() > 2 && text.starts_with("--"),
    }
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
