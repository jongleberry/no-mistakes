//! One flag of a known runtime.

use super::super::runtime::Runtime;
use super::folder::folder_flag;
use super::{Element, Launch, Unreadable};
use no_mistakes_ts_facts::runtime_flags::is_deno_env_file;

/// What the words after a flag are.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Flag {
    /// Code, so no file follows.
    Stop,
    /// The next word is the flag's value.
    SkipValue,
    /// The list does not know the flag, which may take the next word.
    Unknown,
    /// Read whole, with no value to skip.
    Read,
}

/// Whether `next` is a dotenv file written as the value of `word`, for Deno.
pub(super) fn is_env_file_value(
    runtime: Option<Runtime>,
    word: &str,
    next: Option<&Element>,
) -> bool {
    let env_file = matches!(next, Some(Element::Word(value)) if is_deno_env_file(word, value));
    runtime == Some(Runtime::Deno) && env_file
}

/// `deno install -f` forces, and takes no value.
pub(super) fn is_force(runtime: Runtime, installing: bool, word: &str) -> bool {
    installing && runtime == Runtime::Deno && word == "-f"
}

/// Reads the flag `word`, adding to `launch` what it makes the runtime load.
pub(super) fn read_flag(
    runtime: Runtime,
    word: &str,
    next: Option<&Element>,
    unreadable: Unreadable,
    launch: &mut Launch,
) -> Flag {
    let folder = (runtime == Runtime::Bun)
        .then(|| folder_flag("bun", word, next))
        .flatten();
    if let Some(folder) = folder {
        launch.folder = folder;
        return if word.contains('=') {
            Flag::Read
        } else {
            Flag::SkipValue
        };
    }
    if is_env_file_value(Some(runtime), word, next) {
        return Flag::SkipValue;
    }
    if let Some((flag, value)) = word.split_once('=') {
        if runtime.is_inline(flag) {
            return Flag::Stop;
        }
        if runtime.loads(flag) {
            launch.loaded.push(value.to_string());
        }
        Flag::Read
    } else if runtime.is_inline(word) {
        // Shell code that is just a script path runs that script.
        if runtime == Runtime::Shell && unreadable == Unreadable::KeepLink {
            if let Some(Element::Word(code)) = next {
                launch.script = Some(code.clone());
            }
        }
        Flag::Stop
    } else if runtime.takes_value(word) {
        if let Some(Element::Word(value)) = next {
            if runtime.loads(word) {
                launch.loaded.push(value.clone());
            }
        }
        Flag::SkipValue
    } else {
        Flag::Unknown
    }
}

/// Reads one flag of a command string. Bun's folder flag is applied; a shell's
/// flags are not read.
pub(super) fn loose_flag(
    runtime: Option<Runtime>,
    word: &str,
    next: Option<&Element>,
    launch: &mut Launch,
) -> Flag {
    let folder = (runtime == Some(Runtime::Bun))
        .then(|| folder_flag("bun", word, next))
        .flatten();
    let attached = word.split_once('=');
    if let Some(folder) = folder {
        launch.folder = folder;
        return if attached.is_some() {
            Flag::Read
        } else {
            Flag::SkipValue
        };
    }
    if is_env_file_value(runtime, word, next) {
        return Flag::SkipValue;
    }
    let name = attached.map_or(word, |(flag, _)| flag);
    if runtime.is_some_and(|runtime| runtime.is_inline(name)) {
        return Flag::Stop;
    }
    let loads = runtime.is_some_and(|runtime| runtime.loads(name));
    if let Some((_, value)) = attached {
        if loads {
            launch.loaded.push(value.to_string());
        }
        Flag::Read
    } else if runtime.is_some_and(|runtime| runtime.takes_value(word)) {
        if let Some(Element::Word(value)) = next {
            if loads {
                launch.loaded.push(value.clone());
            }
        }
        Flag::SkipValue
    } else {
        Flag::Unknown
    }
}

/// Applies one flag word in `loose_launch`; returns `false` when scanning stops.
pub(super) fn consume_flag(
    current: Option<Runtime>,
    word: &str,
    next: Option<&Element>,
    launch: &mut Launch,
    index: &mut usize,
    after_flag: &mut bool,
) -> bool {
    let flags_of = current.filter(|runtime| *runtime != Runtime::Shell);
    let flag = loose_flag(flags_of, word, next, launch);
    *after_flag = flag == Flag::Unknown;
    match flag {
        Flag::Stop => return false,
        Flag::SkipValue if !matches!(next, Some(Element::Operator)) => *index += 1,
        Flag::SkipValue | Flag::Unknown | Flag::Read => {}
    }
    true
}

pub(super) fn is_timeout_duration(element: Option<&Element>) -> bool {
    match element {
        Some(Element::Unknown) => true,
        Some(Element::Word(word)) => {
            let bytes = word.trim_matches(['"', '\'']).as_bytes();
            bytes
                .first()
                .is_some_and(|b| b.is_ascii_digit() || *b == b'$')
                || (bytes.first() == Some(&b'.') && bytes.get(1).is_some_and(u8::is_ascii_digit))
        }
        _ => false,
    }
}

pub(super) fn is_nice_adjustment(element: Option<&Element>) -> bool {
    match element {
        Some(Element::Unknown) => true,
        Some(Element::Word(word)) => {
            let bytes = word.trim_matches(['"', '\'']).as_bytes();
            bytes
                .first()
                .is_some_and(|b| b.is_ascii_digit() || *b == b'$')
                || (matches!(bytes.first(), Some(b'+' | b'-'))
                    && bytes
                        .get(1)
                        .is_some_and(|b| b.is_ascii_digit() || *b == b'$'))
        }
        _ => false,
    }
}
