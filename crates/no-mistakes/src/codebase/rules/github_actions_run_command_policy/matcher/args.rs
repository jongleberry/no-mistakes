use super::dynamic_match::{could_be_value_flag, possible_terminator};
use super::flag_match::match_at;
use super::ParsedInvocation;
use crate::codebase::rules::github_actions_download_integrity::words::Word;
use crate::codebase::rules::github_actions_run_command_policy::options::ArgMatcher;

pub(super) enum ArgMatch {
    Matched,
    NotMatched,
    DynamicValue { token: String, line: usize },
}

pub(super) fn match_invocation(
    inv: &ParsedInvocation<'_>,
    matcher: &ArgMatcher,
    value_flags: &[String],
    require_value: bool,
) -> ArgMatch {
    let is_flag = matcher
        .tokens
        .first()
        .is_some_and(|token| is_option_token(token));
    if !is_flag {
        return super::positional::match_positionals(
            &inv.positionals,
            &inv.positional_uncertainty,
            &matcher.tokens,
            inv.command_dynamic,
        );
    }
    let global = match_flag_slice(
        &inv.global_args,
        matcher,
        value_flags,
        require_value,
        inv.command_dynamic,
    );
    if matches!(global, ArgMatch::Matched) {
        return ArgMatch::Matched;
    }
    let sub = match_flag_slice(
        &inv.subcommand_args,
        matcher,
        value_flags,
        require_value,
        inv.command_dynamic,
    );
    match (global, sub) {
        (_, ArgMatch::Matched) => ArgMatch::Matched,
        (ArgMatch::DynamicValue { token, line }, _)
        | (_, ArgMatch::DynamicValue { token, line }) => ArgMatch::DynamicValue { token, line },
        _ => ArgMatch::NotMatched,
    }
}

fn match_flag_slice(
    args: &[&Word],
    matcher: &ArgMatcher,
    value_flags: &[String],
    require_value: bool,
    command_dynamic: bool,
) -> ArgMatch {
    let (stop, consumed) = option_terminator(args, value_flags);
    let region = &args[..stop];
    if matcher.tokens.len() > 2 {
        return super::sequence::match_token_sequence_skipping(
            region,
            &matcher.tokens,
            command_dynamic,
            &consumed[..stop],
        );
    }
    let mut index = 0;
    let mut dynamic_hit = None;
    let mut opaque_terminator = None;
    let mut consumed_by: Option<(String, usize)> = None;
    while index < region.len() {
        let word = region[index];
        if is_option_token(&word.text) {
            let consumes_next = !word.text.contains('=') && takes_value(&word.text, value_flags);
            let possible_value_flag = could_be_value_flag(word, command_dynamic, value_flags);
            let next = (consumes_next || possible_value_flag)
                .then(|| region.get(index + 1).copied())
                .flatten();
            let outcome = match_at(
                word,
                next,
                matcher,
                value_flags,
                require_value,
                command_dynamic,
            );
            let pending_consumption = consumed_by.take();
            if consumes_next {
                if let (Some(uncertain), Some(next)) = (&pending_consumption, next) {
                    let after = region.get(index + 2).copied();
                    if !matches!(
                        match_at(
                            next,
                            after,
                            matcher,
                            value_flags,
                            require_value,
                            command_dynamic
                        ),
                        ArgMatch::NotMatched
                    ) {
                        dynamic_hit.get_or_insert_with(|| uncertain.clone());
                    }
                }
            }
            match outcome {
                ArgMatch::Matched => {
                    if let Some(uncertain) =
                        pending_consumption.or_else(|| opaque_terminator.clone())
                    {
                        dynamic_hit.get_or_insert(uncertain);
                    } else {
                        return ArgMatch::Matched;
                    }
                }
                ArgMatch::DynamicValue { token, line } => {
                    dynamic_hit.get_or_insert((token, line));
                }
                ArgMatch::NotMatched => {}
            }
            if !consumes_next {
                if opaque_terminator.is_none() {
                    opaque_terminator = possible_terminator(word, command_dynamic);
                }
                consumed_by = possible_value_flag.then(|| (word.text.clone(), word.line));
            }
            index += 1 + usize::from(consumes_next);
        } else {
            let outcome = match_at(
                word,
                region.get(index + 1).copied(),
                matcher,
                value_flags,
                require_value,
                command_dynamic,
            );
            if let ArgMatch::DynamicValue { token, line } = outcome {
                dynamic_hit.get_or_insert((token, line));
            }
            if opaque_terminator.is_none() {
                opaque_terminator = possible_terminator(word, command_dynamic);
            }
            consumed_by = could_be_value_flag(word, command_dynamic, value_flags)
                .then(|| (word.text.clone(), word.line));
            index += 1;
        }
    }
    match dynamic_hit {
        Some((token, line)) => ArgMatch::DynamicValue { token, line },
        None => ArgMatch::NotMatched,
    }
}

fn option_terminator(args: &[&Word], value_flags: &[String]) -> (usize, Vec<bool>) {
    let mut consumed = vec![false; args.len()];
    let mut index = 0;
    while index < args.len() {
        let word = args[index];
        if word.text == "--" {
            return (index, consumed);
        }
        if is_option_token(&word.text)
            && !word.text.contains('=')
            && takes_value(&word.text, value_flags)
        {
            if index + 1 < args.len() {
                consumed[index + 1] = true;
            }
            index += 2;
            continue;
        }
        index += 1;
    }
    (args.len(), consumed)
}

pub(super) fn is_option_token(text: &str) -> bool {
    text.starts_with('-') && text.len() > 1 && text != "--"
}

pub(super) fn takes_value(flag: &str, value_flags: &[String]) -> bool {
    value_flags.iter().any(|entry| entry == flag)
}

pub(super) fn unwrap_group(text: &str) -> &str {
    text.trim_start_matches(['(', '{'])
        .trim_end_matches([')', '}'])
}
