use super::super::flags::{long_arg, short_kind};
use super::super::shell::Word;
use super::mounts::{classify_mount, classify_volume, MountClass};
use super::WorkspaceHit;

fn unknown(line: usize, token: impl Into<String>, detail: impl Into<String>) -> WorkspaceHit {
    WorkspaceHit {
        line,
        kind: super::WorkspaceHitKind::Unanalyzable {
            token: token.into(),
            detail: detail.into(),
        },
    }
}

#[derive(Default)]
pub(super) struct FlagState {
    user: Option<UserState>,
    workspace: Vec<(String, String, usize)>,
    unknown: Vec<WorkspaceHit>,
    parse_unknown: bool,
}

#[derive(Clone)]
enum UserState {
    Effective,
    Ineffective,
    Dynamic { value: String, line: usize },
}

pub(super) fn scan_flags(words: &[Word], mut index: usize) -> Vec<WorkspaceHit> {
    let mut state = FlagState::default();
    while index < words.len() {
        let word = &words[index];
        if word.text == "--" {
            break;
        }
        if !word.text.starts_with('-') {
            if word.dynamic || word.text.contains('$') || word.text.contains('`') {
                state.unknown.push(unknown(
                    word.line,
                    word.text.clone(),
                    "uses dynamic Docker arguments, so workspace bind mounts and users cannot be checked. Write the arguments literally.".to_string(),
                ));
            }
            break;
        }
        let taken = if word.text.starts_with("--") {
            take_long(word, words, index, &mut state)
        } else {
            take_short(word, words, index, &mut state)
        };
        let Some(taken) = taken else {
            state.parse_unknown = true;
            state.unknown.push(unknown(
                word.line,
                word.text.clone(),
                "uses a Docker option this check does not know, so a workspace bind mount or user flag cannot be ruled out. Use a recognized Docker option spelling.".to_string(),
            ));
            break;
        };
        index += taken;
    }
    if state.parse_unknown {
        return state.unknown;
    }
    if state.workspace.is_empty() {
        return state.unknown;
    }
    if matches!(state.user, Some(UserState::Dynamic { .. })) {
        let Some(UserState::Dynamic { value, line }) = state.user.clone() else {
            unreachable!()
        };
        return vec![unknown(
            line,
            value,
            "uses an empty or dynamic Docker user, so the container user is not proven. Set a literal non-root user.",
        )];
    }
    if matches!(state.user, Some(UserState::Effective)) {
        return state.unknown;
    }
    let mut out = state.unknown;
    out.extend(
        state
            .workspace
            .into_iter()
            .map(|(spec, source, line)| WorkspaceHit::missing(spec, source, line)),
    );
    out
}

fn take_long(word: &Word, words: &[Word], index: usize, state: &mut FlagState) -> Option<usize> {
    let body = word.text.strip_prefix("--")?;
    let (name, inline) = body
        .split_once('=')
        .map(|(name, value)| (name, Some(value)))
        .unwrap_or((body, None));
    let Some(takes_value) = long_arg(name) else {
        return inline.is_some().then_some(1);
    };
    if !takes_value {
        return Some(1);
    }
    let (value, line, used) = if let Some(value) = inline {
        (value.to_string(), word.line, 1)
    } else {
        let next = words.get(index + 1)?;
        (next.text.clone(), next.line, 2)
    };
    record_flag(name, &value, line, state);
    Some(used)
}

fn take_short(word: &Word, words: &[Word], index: usize, state: &mut FlagState) -> Option<usize> {
    let cluster = word.text.strip_prefix('-')?;
    let chars: Vec<char> = cluster.chars().collect();
    let mut pos = 0;
    while pos < chars.len() {
        let takes = short_kind(chars[pos])?;
        let name = chars[pos];
        pos += 1;
        if !takes {
            continue;
        }
        let rest: String = chars[pos..].iter().collect();
        if !rest.is_empty() {
            let value = rest.strip_prefix('=').unwrap_or(&rest).to_string();
            record_flag(&name.to_string(), &value, word.line, state);
            return Some(1);
        }
        let next = words.get(index + 1)?;
        record_flag(&name.to_string(), &next.text, next.line, state);
        return Some(2);
    }
    Some(1)
}

fn record_flag(name: &str, value: &str, line: usize, state: &mut FlagState) {
    if matches!(name, "u" | "user") {
        state.user = Some(user_state(value, line));
        return;
    }
    let class = if matches!(name, "v" | "volume") {
        classify_volume(value)
    } else if name == "mount" {
        classify_mount(value)
    } else {
        MountClass::Quiet
    };
    match class {
        MountClass::Workspace(source) => {
            state.workspace.push((value.to_string(), source, line));
        }
        MountClass::Quiet => {}
        MountClass::Unknown(detail) => state.unknown.push(unknown(line, value.to_string(), detail)),
    }
}

fn user_state(value: &str, line: usize) -> UserState {
    if value.is_empty() || value.contains('$') || value.contains('`') {
        return UserState::Dynamic {
            value: value.to_string(),
            line,
        };
    }
    let user = value.split(':').next().unwrap_or_default();
    if matches!(user, "0" | "root") {
        UserState::Ineffective
    } else {
        UserState::Effective
    }
}
