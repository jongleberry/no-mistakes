use super::{env::EnvState, scan_nested_body, unanalyzable, Hit};
use crate::download_integrity::words::Word;
use crate::run_command_policy::{matcher, options::CompiledOptions};
use crate::shell_options::command_script;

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
    let Some(script) = command_script(name, words, at) else {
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
    command_script(name, words, at).map(|script| script.operand)
}
