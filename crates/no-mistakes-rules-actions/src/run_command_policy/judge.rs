use super::options::CompiledOptions;
use crate::download_integrity::words;

mod abstain;
mod command;
mod dynamic;
mod env;
mod hit;
mod operands;
mod shell_c;
mod wrapper;

pub(in crate::run_command_policy) use env::EnvState;
pub(super) use hit::{Hit, HitKind};

pub(super) use abstain::unanalyzable;
use command::judge_command;
use shell_c::script_operand;

const MAX_NESTED_DEPTH: usize = 4;

pub(in crate::run_command_policy) fn scan_script_with_env(
    script: &str,
    compiled: &CompiledOptions,
    env: &EnvState,
) -> Vec<Hit> {
    let mut hits = Vec::new();
    // Without `commands`, this pass would name policies that do not exist.
    if !compiled.commands.is_empty() {
        scan_nested(script, compiled, 0, 0, env, &mut hits);
    }
    if let Some(required) = &compiled.require_wrapper {
        wrapper::scan(script, compiled, required, env, &mut hits);
    }
    hits.sort_by_key(|hit| hit.line);
    hits
}

fn scan_nested(
    script: &str,
    compiled: &CompiledOptions,
    line_offset: usize,
    depth: usize,
    env: &EnvState,
    hits: &mut Vec<Hit>,
) {
    let parsed = operands::parse(script, line_offset, hits);
    if let Some(reason) = syntax_abstention(&parsed) {
        let detail = format!(
            "contains {reason}, so configured command policies could not be checked. Fix the shell syntax in this step."
        );
        hits.push(unanalyzable(1 + line_offset, String::new(), detail));
        return;
    }
    let mut current_env = env.clone();
    let mut mutation_lines = std::collections::BTreeSet::new();
    for command in &parsed.commands {
        let Some((name, at)) = words::command_at(&command.words) else {
            continue;
        };
        let cmd_line = command.words[at].line + line_offset;
        let dynamic = command.dynamic;
        let judged = judge_command(
            &name,
            &command.words,
            at,
            dynamic,
            line_offset,
            depth,
            compiled,
            &current_env,
            hits,
        );
        if !judged {
            continue;
        }
        if env::shell_env_may_change(&name, &command.words, at, compiled) {
            current_env.mark_mutated();
            mutation_lines.insert(cmd_line);
        }
    }
    for (sub_line, _, body) in &parsed.substitutions {
        let absolute_line = line_offset + sub_line;
        let mut substitution_env = env.clone();
        if mutation_lines.range(..=absolute_line).next().is_some() {
            substitution_env.mark_mutated();
        }
        scan_nested_body(
            body,
            absolute_line,
            "a command substitution",
            depth,
            compiled,
            &substitution_env,
            hits,
        );
    }
}

fn scan_nested_body(
    body: &str,
    line: usize,
    kind: &str,
    depth: usize,
    compiled: &CompiledOptions,
    env: &EnvState,
    hits: &mut Vec<Hit>,
) {
    if depth < MAX_NESTED_DEPTH {
        scan_nested(body, compiled, line.saturating_sub(1), depth + 1, env, hits);
    } else {
        let token = body.lines().next().unwrap_or_default().trim().to_owned();
        let detail = format!(
            "exceeds the shell nesting limit at {kind}, so configured command policies could not be checked there. Move the nested commands to a direct run step."
        );
        hits.push(unanalyzable(line, token, detail));
    }
}

fn syntax_abstention(parsed: &words::Parse) -> Option<&'static str> {
    if parsed.unterminated_heredoc {
        return Some("an unterminated here-document");
    }
    if parsed.unterminated_quote {
        return Some("an unterminated quote");
    }
    parsed
        .unterminated_substitution
        .then_some("an unterminated shell expansion")
}

#[cfg(test)]
mod core_tests;
#[cfg(test)]
mod dynamic_command_tests;
#[cfg(test)]
mod shell_tests;
#[cfg(test)]
pub(in crate::run_command_policy) mod tests;
