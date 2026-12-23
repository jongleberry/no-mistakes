//! One command against the `commands` entries.

use super::{abstain, env, shell_c, unanalyzable, EnvState, Hit};
use crate::download_integrity::words::Word;
use crate::run_command_policy::matcher::{self, MatchOutcome};
use crate::run_command_policy::options::CompiledOptions;

/// Judge the one command whose name is `words[at]`. The command pass does this
/// for every command it reads, and the wrapper pass for every command it has to
/// read itself. `false` when the name or text cannot be judged.
#[expect(
    clippy::too_many_arguments,
    reason = "internal scan helper threading shared scan state"
)]
pub(super) fn judge_command(
    name: &str,
    words: &[Word],
    at: usize,
    dynamic: bool,
    line_offset: usize,
    depth: usize,
    compiled: &CompiledOptions,
    env: &EnvState,
    hits: &mut Vec<Hit>,
) -> bool {
    let line = words[at].line + line_offset;
    if abstain::command(name, &words[at], dynamic, line, compiled, hits) {
        return false;
    }
    if !shell_c::try_scan_shell_c(
        name,
        words,
        dynamic,
        at,
        line_offset,
        depth,
        compiled,
        env,
        hits,
    ) {
        check_command(words, at, dynamic, line_offset, compiled, env, hits);
    }
    true
}

fn check_command(
    words: &[Word],
    at: usize,
    command_dynamic: bool,
    line_offset: usize,
    compiled: &CompiledOptions,
    env: &EnvState,
    hits: &mut Vec<Hit>,
) {
    let mut dynamic_subcommand_reported = false;
    for policy in &compiled.commands {
        match matcher::match_command(words, at, command_dynamic, policy) {
            MatchOutcome::NoMatch => {}
            MatchOutcome::DynamicSubcommand { token, line } => {
                if !dynamic_subcommand_reported {
                    dynamic_subcommand_reported = true;
                    let detail = format!(
                        "passes dynamic subcommand `{token}` to `{}`, which cannot be statically checked against configured command policies. Use a literal subcommand name.",
                        policy.command[0]
                    );
                    hits.push(unanalyzable(line + line_offset, token, detail));
                }
            }
            MatchOutcome::Matched(inv) => {
                for mut hit in matcher::evaluate_policy(&inv, policy) {
                    hit.line += line_offset;
                    hits.push(hit);
                }
                env::evaluate_env(words, at, policy, env, line_offset, hits);
            }
        }
    }
}
