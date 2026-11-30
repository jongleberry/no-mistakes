use super::super::dynamic_match::dynamic_word_could_start_with;
use super::{could_be_value_flag, dynamic_word_could_match_literal, fixed_scalar_option};
use super::{is_expanded_word, is_option_token, possible_terminator, takes_value, ArgMatch, Word};

#[derive(Clone, Copy)]
enum Phase {
    Scanning,
    Ended,
    Consuming,
}

const PHASES: [Phase; 3] = [Phase::Scanning, Phase::Ended, Phase::Consuming];

pub(super) fn match_possible_sequence(
    args: &[&Word],
    tokens: &[String],
    command_dynamic: bool,
    value_flags: &[String],
) -> ArgMatch {
    let mut current = vec![[false; 3]; tokens.len()];
    let mut next = current.clone();
    current[0][Phase::Scanning as usize] = true;
    let mut first_expansion = None;
    for &word in args {
        if is_expanded_word(word) {
            first_expansion.get_or_insert(word);
        }
        next.fill([false; 3]);
        let edges = transitions(word, command_dynamic, value_flags);
        for (prefix, phases) in current.iter().enumerate() {
            let literal_option = is_option_token(&tokens[prefix]) || tokens[prefix] == "--";
            let matches_word = word.text == tokens[prefix] && !is_expanded_word(word)
                || dynamic_word_could_match_literal(word, command_dynamic, &tokens[prefix]);
            for phase in PHASES {
                if !phases[phase as usize] {
                    continue;
                }
                for &(destination, positional) in &edges[phase as usize] {
                    let advanced = if positional {
                        if matches_word && (!literal_option || matches!(destination, Phase::Ended))
                        {
                            prefix + 1
                        } else {
                            0
                        }
                    } else {
                        prefix
                    };
                    if advanced == tokens.len() {
                        let cause = first_expansion.unwrap_or(word);
                        return ArgMatch::DynamicValue {
                            token: cause.text.clone(),
                            line: cause.line,
                        };
                    }
                    next[advanced][destination as usize] = true;
                    next[0][destination as usize] = true;
                }
            }
        }
        std::mem::swap(&mut current, &mut next);
    }
    ArgMatch::NotMatched
}

fn transitions(
    word: &Word,
    command_dynamic: bool,
    value_flags: &[String],
) -> [Vec<(Phase, bool)>; 3] {
    use Phase::{Consuming, Ended, Scanning};

    let split = word.expansion_may_split;
    let scanning = if word.text == "--" {
        vec![(Ended, false)]
    } else if takes_value(&word.text, value_flags) {
        vec![(Consuming, false)]
    } else if !is_expanded_word(word) {
        vec![(Scanning, !is_option_token(&word.text))]
    } else {
        let mut outcomes = Vec::new();
        if split
            || dynamic_word_could_start_with(word, command_dynamic, "-")
            || fixed_scalar_option(word)
        {
            outcomes.push((Scanning, false));
        }
        if !fixed_scalar_option(word) {
            outcomes.push((Scanning, true));
        }
        if possible_terminator(word, command_dynamic).is_some() || split {
            outcomes.push((Ended, false));
        }
        if could_be_value_flag(word, command_dynamic, value_flags)
            || split && !value_flags.is_empty()
        {
            outcomes.push((Consuming, false));
        }
        outcomes
    };
    let mut consuming = vec![(Scanning, false)];
    if split {
        consuming.extend([(Consuming, false), (Scanning, true), (Ended, false)]);
    }
    [scanning, vec![(Ended, true)], consuming]
}
