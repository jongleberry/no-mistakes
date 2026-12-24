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
    let env_file = matches!(next, Some(Element::Word(value)) if is_deno_env_file(word, value));
    if runtime == Runtime::Deno && env_file {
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
