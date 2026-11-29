use super::args::{is_option_token, takes_value, ArgMatch};
use super::dynamic_match::{
    could_be_value_flag, dynamic_word_could_match_literal, is_expanded_word, possible_terminator,
};
use super::sequence::match_token_sequence_masked;
use crate::codebase::rules::github_actions_download_integrity::words::Word;

pub(super) fn match_positionals(
    words: &[&Word],
    indefinite: &[bool],
    tokens: &[String],
    command_dynamic: bool,
) -> ArgMatch {
    if tokens.len() == 1 {
        return match_one(words, indefinite, &tokens[0], command_dynamic);
    }
    let checked = match_token_sequence_masked(words, tokens, command_dynamic, &[], indefinite);
    if !matches!(checked, ArgMatch::NotMatched) {
        return checked;
    }
    match_through_optional_options(words, indefinite, tokens, command_dynamic)
}

fn match_one(
    words: &[&Word],
    indefinite: &[bool],
    target: &str,
    command_dynamic: bool,
) -> ArgMatch {
    let mut dynamic_hit = None;
    for (index, word) in words.iter().enumerate() {
        let uncertain = indefinite.get(index).copied().unwrap_or(false);
        if word.text == target && !is_expanded_word(word) {
            if !uncertain {
                return ArgMatch::Matched;
            }
            dynamic_hit.get_or_insert_with(|| (word.text.clone(), word.line));
            continue;
        }
        if dynamic_word_could_match_literal(word, command_dynamic, target) {
            dynamic_hit.get_or_insert_with(|| (word.text.clone(), word.line));
        }
    }
    match dynamic_hit {
        Some((token, line)) => ArgMatch::DynamicValue { token, line },
        None => ArgMatch::NotMatched,
    }
}

pub(super) fn positional_words<'a>(
    args: &[&'a Word],
    command_dynamic: bool,
    value_flags: &[String],
) -> (Vec<&'a Word>, Vec<bool>) {
    let mut words = Vec::new();
    let mut indefinite = Vec::new();
    let mut state = OptionState {
        scanning: true,
        ..OptionState::default()
    };
    for &word in args {
        let option = is_option_token(&word.text);
        let optional = is_expanded_word(word) && !fixed_scalar_option(word);
        let terminator = word.text == "--";
        let starts_with_expansion = optional && word.text.starts_with(['$', '`']);
        if state.ended
            || state.scanning && !terminator && (!option || optional)
            || state.consuming && word.expansion_may_split
        {
            words.push(word);
            indefinite.push(
                state.consuming
                    || state.scanning && (terminator || option || starts_with_expansion),
            );
        }
        state = state.advance(word, command_dynamic, value_flags, terminator);
    }
    (words, indefinite)
}

#[derive(Default)]
struct OptionState {
    scanning: bool,
    ended: bool,
    consuming: bool,
}

impl OptionState {
    fn advance(
        &self,
        word: &Word,
        command_dynamic: bool,
        value_flags: &[String],
        terminator: bool,
    ) -> Self {
        let mut next = Self {
            scanning: self.consuming,
            ended: self.ended || self.consuming && word.expansion_may_split,
            consuming: self.consuming && word.expansion_may_split,
        };
        if self.scanning {
            if terminator {
                next.ended = true;
            } else if takes_value(&word.text, value_flags) {
                next.consuming = true;
            } else {
                next.scanning = true;
                next.ended |= possible_terminator(word, command_dynamic).is_some();
                next.consuming |= could_be_value_flag(word, command_dynamic, value_flags)
                    || word.expansion_may_split && !value_flags.is_empty();
            }
        }
        next
    }
}

fn fixed_scalar_option(word: &Word) -> bool {
    !word.expansion_may_split
        && (word.text.starts_with("--")
            || word
                .text
                .split_once('=')
                .is_some_and(|(name, _)| !name.contains(['$', '`'])))
}

fn match_through_optional_options(
    words: &[&Word],
    indefinite: &[bool],
    tokens: &[String],
    command_dynamic: bool,
) -> ArgMatch {
    let mut reachable = vec![None; tokens.len()];
    let mut lengths = vec![false; tokens.len()];
    lengths[0] = true;
    for (index, &word) in words.iter().enumerate() {
        let optional = indefinite[index];
        for matched in (1..=tokens.len()).rev() {
            let target = &tokens[matched - 1];
            let can_match = (word.text == *target && !is_expanded_word(word))
                || dynamic_word_could_match_literal(word, command_dynamic, target);
            let next = lengths[matched - 1] && can_match;
            let cause = reachable[matched - 1].or(indefinite[index].then_some(word));
            if matched == tokens.len() {
                if next {
                    let cause = cause.unwrap_or(word);
                    return ArgMatch::DynamicValue {
                        token: cause.text.clone(),
                        line: cause.line,
                    };
                }
            } else if next {
                lengths[matched] = true;
                reachable[matched] = cause;
            } else if optional && lengths[matched] {
                reachable[matched] = reachable[matched].or(Some(word));
            } else {
                lengths[matched] = false;
                reachable[matched] = None;
            }
        }
    }
    ArgMatch::NotMatched
}
