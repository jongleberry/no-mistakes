use crate::codebase::rules::github_actions_download_integrity::words::Word;

const CLUSTERED_C_FLAGS: &str = "abcefhkmnptuvxBCEHPTilrs";

pub(super) fn shell_c_operand(words: &[Word], mut index: usize) -> Option<&Word> {
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "--command" || takes_clustered_c(text) {
            let operand = words.get(index + 1)?;
            return if operand.text == "--" {
                words.get(index + 2)
            } else {
                Some(operand)
            };
        }
        if !text.starts_with('-') {
            return None;
        }
        index += 1 + usize::from(matches!(text, "-o" | "-O" | "--rcfile"));
    }
    None
}

fn takes_clustered_c(text: &str) -> bool {
    let Some(cluster) = text.strip_prefix('-').filter(|body| !body.starts_with('-')) else {
        return false;
    };
    let Some((before, after)) = cluster.split_once('c') else {
        return false;
    };
    before
        .chars()
        .chain(after.chars())
        .all(|ch| CLUSTERED_C_FLAGS.contains(ch))
}

pub(super) fn clustered_value_option(text: &str, values: &str, flags: Option<&str>) -> bool {
    let Some(cluster) = text.strip_prefix('-').filter(|body| !body.starts_with('-')) else {
        return false;
    };
    let Some(last) = cluster.chars().last().filter(|last| values.contains(*last)) else {
        return false;
    };
    let prefix = cluster.strip_suffix(last).unwrap_or_default();
    !prefix.is_empty() && flags.is_none_or(|flags| prefix.chars().all(|ch| flags.contains(ch)))
}

pub(super) fn last_pipe_in_parent<'a>(name: &str, options: impl Iterator<Item = &'a str>) -> bool {
    if matches!(name, "zsh" | "ksh") {
        return true;
    }
    if name != "bash" {
        return false;
    }
    let mut options = options.take_while(|word| *word != "--command" && !takes_clustered_c(word));
    let mut lastpipe = false;
    while let Some(option) = options.next() {
        let takes_option = matches!(option, "-O" | "+O")
            || clustered_value_option(option, "O", Some(CLUSTERED_C_FLAGS))
            || option.strip_prefix('+').is_some_and(|flags| {
                flags.ends_with('O')
                    && flags[..flags.len() - 1]
                        .chars()
                        .all(|ch| CLUSTERED_C_FLAGS.contains(ch))
            });
        if takes_option && options.next() == Some("lastpipe") {
            lastpipe = option.starts_with('-');
        }
    }
    lastpipe
}
