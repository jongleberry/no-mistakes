//! One command against the `commands` entries.

use super::{abstain, env, shell_c, unanalyzable, EnvState, Hit};
use crate::download_integrity::words::Word;
use crate::run_command_policy::matcher::{self, MatchOutcome};
use crate::run_command_policy::options::CompiledOptions;

/// Where the command being judged sits.
pub(super) struct Scan<'a> {
    pub(super) compiled: &'a CompiledOptions,
    pub(super) env: &'a EnvState,
    pub(super) line_offset: usize,
    pub(super) depth: usize,
}

/// Judge the one command whose name is `words[at]`. The command pass does this
/// for every command it reads, and the wrapper pass for every command it has to
/// read itself.
pub(super) fn judge_command(
    name: &str,
    words: &[Word],
    at: usize,
    dynamic: bool,
    scan: &Scan<'_>,
    hits: &mut Vec<Hit>,
) {
    let line = words[at].line + scan.line_offset;
    if abstain::command(name, &words[at], dynamic, line, scan.compiled, hits) {
        return;
    }
    if !shell_c::try_scan_shell_c(
        name,
        words,
        dynamic,
        at,
        scan.line_offset,
        scan.depth,
        scan.compiled,
        scan.env,
        hits,
    ) {
        check_command(words, at, dynamic, scan, hits);
    }
}

fn check_command(
    words: &[Word],
    at: usize,
    command_dynamic: bool,
    scan: &Scan<'_>,
    hits: &mut Vec<Hit>,
) {
    let mut dynamic_subcommand_reported = false;
    for policy in &scan.compiled.commands {
        match matcher::match_command(words, at, command_dynamic, policy) {
            MatchOutcome::NoMatch => {}
            MatchOutcome::DynamicSubcommand { token, line } => {
                if !dynamic_subcommand_reported {
                    dynamic_subcommand_reported = true;
                    let detail = format!(
                        "passes dynamic subcommand `{token}` to `{}`, which cannot be statically checked against configured command policies. Use a literal subcommand name.",
                        policy.command[0]
                    );
                    hits.push(unanalyzable(line + scan.line_offset, token, detail));
                }
            }
            MatchOutcome::Matched(inv) => {
                for mut hit in matcher::evaluate_policy(&inv, policy) {
                    hit.line += scan.line_offset;
                    hits.push(hit);
                }
                env::evaluate_env(words, at, policy, scan.env, scan.line_offset, hits);
            }
        }
    }
}
