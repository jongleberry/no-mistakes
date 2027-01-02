use super::lex::{command_words, Boundary, Lexer, Shell};
use case_unset::CaseUnsetCtx;
use command::remember_command;
use flow::Flow;

mod assign;
mod branch_frame;
mod case_frame;
mod case_unset;
mod command;
mod condition;
mod flow;
mod frames;
mod guard;
mod loop_frame;
mod references;
mod state;
mod write_sets;

#[cfg(test)]
mod loop_budget_tests;
#[cfg(test)]
mod loop_tests;
#[cfg(test)]
mod tests;

pub use no_mistakes_actions_engine::ids::BASH_EMPTY_ARRAY_NOUNSET as RULE_ID;

#[derive(Default)]
pub struct ScanResult<'a> {
    pub findings: Vec<(&'a str, usize)>,
    pub unanalyzable: Vec<(usize, String)>,
}

// Both flow and write collection consume the same Bash command grammar.
// A condition is a list of commands. Its first pipeline can itself be a loop.
fn condition_loop<'a>(mut names: impl Iterator<Item = &'a str>) -> bool {
    matches!(names.find(|name| *name != "!"), Some("while" | "until"))
}

#[must_use]
pub fn analyze(source: &str) -> ScanResult<'_> {
    let mut flow = Flow::default();
    let mut hits = Vec::new();
    let mut commands = Vec::new();
    Lexer::new(source, Shell::Bash).commands(|words, scope, boundary| {
        commands.push(write_sets::Command {
            words,
            scope,
            boundary,
        });
    });
    let write_sets = write_sets::WriteSets::new(&commands);
    let mut index = 0;
    while index < commands.len() {
        let command = &commands[index];
        let mut ref_unanalyzable = Vec::new();
        let restart = flow.command(
            index,
            command,
            &write_sets,
            hits.len(),
            |analyzed_index, state, frames| {
                let command = &commands[analyzed_index];
                let mut deferred = None;
                let reachable = !frames::has_dead_arm(frames);
                if reachable && !state.active && state.nounset_effect.is_none() {
                    deferred = flow::enclosing_function(frames);
                }
                if reachable && (state.active || deferred.is_some()) {
                    let (mut deferred_hits, warnings) = match deferred {
                        Some(group) => (
                            Some(&mut group.deferred_expansions.hits),
                            &mut group.deferred_expansions.unanalyzable,
                        ),
                        None => (None, &mut ref_unanalyzable),
                    };
                    let mut expansion_state = None;
                    let case_pattern = command.boundary == Boundary::CasePattern;
                    let head = (!case_pattern)
                        .then(|| {
                            command_words(&command.words)
                                .find(|word| assign::array_assignment(word.raw).is_none())
                        })
                        .flatten();
                    let split = head
                        .and_then(|head| {
                            command
                                .words
                                .iter()
                                .position(|word| std::ptr::eq(word, head))
                        })
                        .unwrap_or(0);
                    let arguments = command.words[split..].iter().filter(|word| !word.redirect);
                    let redirects = command.words.iter().filter(|word| word.redirect);
                    let prefixes = command.words[..split].iter().filter(|word| !word.redirect);
                    for word in arguments.chain(redirects).chain(prefixes) {
                        if case_pattern && word.raw == "*" {
                            break;
                        }
                        references::inspect_word(
                            word,
                            state,
                            &mut expansion_state,
                            &write_sets,
                            !case_pattern && head.is_none() && !word.redirect,
                            |name, line| {
                                if let Some(sink) = deferred_hits.as_deref_mut() {
                                    sink.push((name, line));
                                } else {
                                    hits.push((name, line));
                                }
                            },
                            warnings,
                        );
                    }
                }
                if command.boundary == Boundary::CasePattern {
                    let mut invalidate = |name: Option<&str>| {
                        frames.invalidate_arithmetic(name);
                        if let Some(frames::Frame::Case(case)) = frames.last_mut() {
                            case.touch_pattern_write(name);
                        }
                    };
                    condition::collect_pattern_writes(&command.words, |name| {
                        state.apply_arithmetic_write(name, &mut invalidate);
                    });
                    for word in command.words.iter().take_while(|word| word.raw != "*") {
                        write_sets
                            .arithmetic_dependencies
                            .inline_written_by(word, |name| {
                                state.apply_arithmetic_write(name, &mut invalidate);
                            });
                    }
                } else {
                    remember_command(
                        &command.words,
                        command.scope > 0,
                        write_sets.call_is_callback(analyzed_index),
                        &write_sets.arithmetic_dependencies,
                        state,
                        frames,
                    );
                }
            },
        );
        flow.unanalyzable.extend(ref_unanalyzable);
        if let Some((next_index, _truncate_hits, truncate_unanalyzable)) = restart {
            flow.truncate_unanalyzable(truncate_unanalyzable);
            index = next_index;
        } else {
            index += 1;
        }
    }
    if !flow.call_time_hits.is_empty() {
        let called = flow.call_time_hits;
        hits.extend(
            commands
                .iter()
                .flat_map(|command| &command.words)
                .flat_map(|word| {
                    word.refs
                        .iter()
                        .map(|array_ref| (array_ref.name, array_ref.line))
                })
                .filter(|hit| called.contains(hit)),
        );
    }
    let mut seen_hits = rustc_hash::FxHashSet::default();
    hits.retain(|hit| seen_hits.insert(*hit));
    hits.sort_by_key(|&(_, line)| line);
    let mut seen_unan = rustc_hash::FxHashSet::default();
    flow.unanalyzable.retain(|(line, msg)| {
        let shadowed = msg
            .strip_prefix("array `")
            .and_then(|rest| rest.split_once("` "))
            .is_some_and(|(name, _)| seen_hits.contains(&(name, *line)));
        !shadowed && seen_unan.insert((*line, msg.clone()))
    });
    ScanResult {
        findings: hits,
        unanalyzable: flow.unanalyzable,
    }
}
