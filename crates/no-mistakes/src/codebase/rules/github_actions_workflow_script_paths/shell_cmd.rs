use crate::codebase::rules::github_actions_download_integrity::words::Word;

const CLUSTERED_C_FLAGS: &str = "abcefhkmnptuvxBCEHPTilrs";

pub(super) fn shell_c_operand(words: &[Word], mut index: usize) -> Option<&Word> {
    let mut saw_c = false;
    while let Some(word) = words.get(index) {
        let text = word.text.as_str();
        if text == "--" || text == "-" {
            return saw_c.then(|| words.get(index + 1)).flatten();
        }
        if !text.starts_with(['-', '+']) {
            return saw_c.then_some(word);
        }
        if text == "--command" || takes_clustered_c(text) {
            saw_c = true;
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

pub(super) fn ruby_clustered_value_option(text: &str) -> bool {
    let Some(cluster) = text.strip_prefix('-').filter(|body| !body.starts_with('-')) else {
        return false;
    };
    let Some(last) = cluster.chars().last().filter(|last| "IrE".contains(*last)) else {
        return false;
    };
    let prefix = cluster.strip_suffix(last).unwrap_or_default();
    if prefix.is_empty() {
        return false;
    }
    let bytes = prefix.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'a' | b'c' | b'd' | b'l' | b'p' | b's' | b'v' | b'w' | b'W' | b'y' => i += 1,
            b'0' => {
                i += 1;
                let mut digits = 0;
                while i < bytes.len() && digits < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                    i += 1;
                    digits += 1;
                }
            }
            _ => return false,
        }
    }
    true
}

pub(super) fn last_pipe_in_parent<'a>(name: &str, mut options: impl Iterator<Item = &'a str>) -> bool {
    if matches!(name, "zsh" | "ksh") {
        return true;
    }
    if name != "bash" {
        return false;
    }
    let mut lastpipe = false;
    while let Some(option) = options.next() {
        if matches!(option, "--" | "-") || !option.starts_with(['-', '+']) {
            break;
        }
        if matches!(option, "--rcfile" | "--init-file") {
            let _ = options.next();
            continue;
        }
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
