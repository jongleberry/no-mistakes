use super::lex::{command_words, Boundary, Lexer, Shell};
use command::remember_command;
use flow::Flow;
use state::{ArrayState, UnanalyzableReason};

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
mod state;
mod write_sets;

#[cfg(test)]
mod loop_budget_tests;
#[cfg(test)]
mod loop_tests;
#[cfg(test)]
mod tests;

pub const RULE_ID: &str = "bash-empty-array-nounset";

#[derive(Default)]
pub(super) struct ScanResult<'a> {
    pub findings: Vec<(&'a str, usize)>,
    pub unanalyzable: Vec<(usize, String)>,
}

pub(super) fn analyze(source: &str) -> ScanResult<'_> {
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
        let restart = flow.command(index, command, &write_sets, hits.len(), |analyzed_index, state, frames| {
            let command = &commands[analyzed_index];
            let mut deferred = None;
            let reachable = !flow::dead_arm(frames);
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
                let head = (!case_pattern).then(|| {
                    command_words(&command.words)
                        .find(|word| assign::array_assignment(word.raw).is_none())
                }).flatten();
                let split = head.and_then(|head| command.words.iter().position(|word| std::ptr::eq(word, head)))
                    .unwrap_or(0);
                let arguments = command.words[split..].iter().filter(|word| !word.redirect);
                let redirects = command.words.iter().filter(|word| word.redirect);
                let prefixes = command.words[..split].iter().filter(|word| !word.redirect);
                for word in arguments.chain(redirects).chain(prefixes) {
                    if case_pattern && word.raw == "*" {
                        break;
                    }
                    let reference_state = expansion_state.as_ref().unwrap_or(state);
                    for (name, line) in word.refs.iter().copied() {
                    match reference_state.arrays.get(name).copied() {
                        Some(ArrayState::MaybeEmpty) if reference_state.guarded_maybe.contains(name) => {
                            warnings.push((
                                line,
                                format!(
                                    "array `{name}` safety could not be proved under guarding condition; guard with ${{{name}[@]+...}}"
                                ),
                            ));
                        }
                        Some(ArrayState::Empty | ArrayState::MaybeEmpty) => {
                            if let Some(deferred_hits) = deferred_hits.as_deref_mut() {
                                deferred_hits.push((name, line));
                            } else {
                                hits.push((name, line));
                            }
                        }
                        _ => {
                            if let Some(&reason) = reference_state.unanalyzable.get(name) {
                                let cause = match reason {
                                    UnanalyzableReason::LoopWidening => "after loop widening",
                                    UnanalyzableReason::DynamicUnset => "after dynamic `unset`",
                                    UnanalyzableReason::MapfileCallback => {
                                        "after `mapfile -C` callback"
                                    }
                                    UnanalyzableReason::ArithmeticWrite => {
                                        "after arithmetic array write"
                                    }
                                };
                                warnings.push((
                                    line,
                                    format!(
                                        "array `{name}` safety could not be proved {cause}; guard with ${{{name}[@]+...}}"
                                    ),
                                ));
                            }
                        }
                    }
                    }
                    let mut write = |name: Option<&str>| {
                        expansion_state
                            .get_or_insert_with(|| state.clone())
                            .apply_arithmetic_write(name, |_| {});
                    };
                    if !case_pattern && head.is_none() && !word.redirect {
                        write_sets.arithmetic_dependencies.written_by(std::slice::from_ref(word), &mut write);
                        if let Some(assignment) = assign::array_assignment(word.raw) {
                            assign::remember_array(
                                expansion_state.get_or_insert_with(|| state.clone()),
                                word,
                                assignment,
                                false,
                                false,
                                &mut Vec::new(),
                            );
                        }
                    } else {
                        write_sets.arithmetic_dependencies.inline_written_by(word, write);
                    }
                }
            }
            if command.boundary == Boundary::CasePattern {
                let mut write = |name: &str| {
                    state.mark_arith_write(name);
                    if let Some(frames::Frame::Case(case)) = frames.last_mut() {
                        case.touch_pattern_write(Some(name));
                    }
                };
                condition::vars::collect_pattern_writes(&command.words, &mut write);
                for word in command.words.iter().take_while(|word| word.raw != "*") {
                    write_sets.arithmetic_dependencies.inline_written_by(word, |name| {
                        state.apply_arithmetic_write(name, |name| {
                            if let Some(frames::Frame::Case(case)) = frames.last_mut() {
                                case.touch_pattern_write(name);
                            }
                        });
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
        });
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
                .flat_map(|word| word.refs.iter().copied())
                .filter(|hit| called.contains(hit)),
        );
    }
    let mut seen_hits = crate::fx::FxHashSet::default();
    hits.retain(|hit| seen_hits.insert(*hit));
    hits.sort_by_key(|&(_, line)| line);
    let mut seen_unan = crate::fx::FxHashSet::default();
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
