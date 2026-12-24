//! Reading words that any program may stand in front of.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{basename, runtime, Runtime};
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
        // A shell's flags never name a file that another word would hide.
        let flags_of = current.filter(|runtime| *runtime != Runtime::Shell);
        if word.starts_with('-') {
            after_flag = false;
            if let Some((flag, value)) = word.split_once('=') {
                if flags_of.is_some_and(|runtime| runtime.is_inline(flag)) {
                    break;
                }
                if flags_of.is_some_and(|runtime| runtime.loads(flag)) {
                    launch.loaded.push(value.to_string());
                }
            } else if flags_of.is_some_and(|runtime| runtime.is_inline(word)) {
                break;
            } else if let Some(runtime) = flags_of.filter(|runtime| runtime.takes_value(word)) {
                if let Some(Element::Word(value)) = elements.get(index) {
                    if runtime.loads(word) {
                        launch.loaded.push(value.clone());
                    }
                }
                index += 1;
            } else {
                after_flag = true;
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
    launch
}
