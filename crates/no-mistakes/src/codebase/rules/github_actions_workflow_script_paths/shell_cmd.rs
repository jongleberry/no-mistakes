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
        if !text.starts_with(['-', '+']) {
            return None;
        }
        index +=
            1 + usize::from(takes_option_name(text) || matches!(text, "--rcfile" | "--init-file"));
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
        if takes_option_name(option) && options.next() == Some("lastpipe") && option.ends_with('O')
        {
            lastpipe = option.starts_with('-');
        }
    }
    lastpipe
}

pub(super) fn takes_option_name(text: &str) -> bool {
    let Some(flags) = text.strip_prefix(['-', '+']) else {
        return false;
    };
    let Some(prefix) = flags.strip_suffix(['o', 'O']) else {
        return false;
    };
    prefix.chars().all(|flag| CLUSTERED_C_FLAGS.contains(flag))
}
