use super::{env::EnvState, scan_nested_body, shell_options, unanalyzable, Hit};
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
    let dynamic =
        matcher::is_dynamic_word(operand, dynamic) && !operand.script_commands_are_written();
    if dynamic {
        let detail = format!(
            "passes a dynamic script to `{name} -c`, which cannot be statically checked against configured command policies. Inline the literal command or run it directly."
        );
        hits.push(unanalyzable(op_line, operand.text.clone(), detail));
    }
    if !dynamic || operand.holds_escaped_quotes() {
        scan_nested_body(
            &operand.script(),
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
    /// The shell's own entry also judges its options.
    judge_shell: bool,
}

/// The shell runs the first word after its options, when one of them holds `c`.
fn shell_script<'a>(name: &str, words: &'a [Word], at: usize) -> Option<ShellScript<'a>> {
    if !matches!(name, "bash" | "sh" | "zsh") {
        return None;
    }
    let read = shell_options::read(name, at + 1, |index| {
        words.get(index).map(|word| (word.text.as_str(), false))
    });
    let operand = words
        .get(read.operand)
        .filter(|_| read.command && !read.runs_nothing)?;
    Some(ShellScript {
        operand,
        judge_shell: read.judge_shell,
    })
}
