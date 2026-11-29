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
    if matcher.tokens.len() > 2 {
        let (stop, consumed) = option_terminator(args, value_flags);
        return super::sequence::match_token_sequence_skipping(
            &args[..stop],
            &matcher.tokens,
            command_dynamic,
            &consumed[..stop],
        );
    }
    super::flag_paths::match_flags(args, matcher, value_flags, require_value, command_dynamic)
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
