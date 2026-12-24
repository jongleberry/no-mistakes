//! Reading words that any program may stand in front of.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{basename, runtime, Runtime};
use super::flag::Flag;
use super::folder::folder_flag;
use super::{Element, Launch};

/// The first word naming a file that a runtime would run, with only the flags
/// of a known runtime interpreted.
pub(super) fn loose_launch(
    elements: &[Element],
    mut current: Option<Runtime>,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let mut launch = Launch::default();
    let (mut index, mut after_flag) = (0, false);
    while let Some(element) = elements.get(index) {
        index += 1;
        let word = match element {
            Element::Word(word) => word.as_str(),
            Element::Spread => continue,
            Element::Unknown if after_flag => {
                after_flag = false;
                continue;
            }
            Element::Unknown => break,
        };
        if word.starts_with('-') {
            // A shell's flags never name a file that another word would hide.
            let flags_of = current.filter(|runtime| *runtime != Runtime::Shell);
            let flag = loose_flag(flags_of, word, elements.get(index), &mut launch);
            after_flag = flag == Flag::Unknown;
            match flag {
                Flag::Stop => break,
                Flag::SkipValue => index += 1,
                Flag::Unknown | Flag::Read => {}
            }
            continue;
        }
        after_flag = false;
        // An assignment such as `NODE_ENV=test` sets the environment.
        if word.contains('=') {
            continue;
        }
        let found = runtime(basename(word));
        if looks_like_file_path(word) && (found.is_none() || is_file(word)) {
            launch.script = Some(word.to_string());
            break;
        }
        current = found.or(current);
    }
    std::mem::take(&mut launch.folder).apply(launch)
}

/// Reads one flag of a command string. Bun's folder flag is applied; a shell's
/// flags are not read.
fn loose_flag(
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
