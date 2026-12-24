//! Which files a command runs, from its words in order.

use super::resolve::looks_like_file_path;
use super::runtime::{basename, runtime, Runtime};

mod head;
mod loose;
use head::{head, Head};
use loose::loose_launch;

/// One word of a command.
pub(super) enum Element {
    Word(String),
    /// A value that cannot be read statically.
    Unknown,
    Spread,
}

/// What an array launch does when its command or a spread hides which word is
/// the script.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Unreadable {
    /// `spawn` and `execFile`: add no edge, so none is a guess.
    Quiet,
    /// `Bun.spawn`: `[bunExe(), "x.ts"]` and `["node", ...flags, "x.mjs"]` are
    /// ordinary code whose script has always been linked, so keep that edge.
    KeepLink,
}

#[derive(Default)]
pub(super) struct Launch {
    pub(super) script: Option<String>,
    /// Modules and configs the runtime loads besides the script.
    pub(super) loaded: Vec<String>,
}

/// The files run by an argument array, whose first element is the command.
pub(super) fn argv_launch(
    elements: &[Element],
    unreadable: Unreadable,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    match head(elements, is_file) {
        Head::Runtime(runtime, name, start) => {
            runtime_launch(&elements[start..], runtime, name, unreadable, is_file)
        }
        Head::Script(script) => wrapped_launch(elements, unreadable, is_file)
            .filter(|_| !is_file(script))
            .unwrap_or_else(|| Launch {
                script: Some(script.to_string()),
                loaded: Vec::new(),
            }),
        Head::Unreadable(start) if unreadable == Unreadable::KeepLink => {
            loose_launch(&elements[start..], Some(Runtime::Node), is_file)
        }
        Head::Nothing => wrapped_launch(elements, unreadable, is_file).unwrap_or_default(),
        Head::Unreadable(_) => Launch::default(),
    }
}

/// `cross-env A=1 node x.ts` and `timeout 10 node x.ts`: in a `Bun.spawn`
/// array an unknown program in front of a known runtime runs what follows it.
fn wrapped_launch(
    elements: &[Element],
    unreadable: Unreadable,
    is_file: &dyn Fn(&str) -> bool,
) -> Option<Launch> {
    if unreadable != Unreadable::KeepLink {
        return None;
    }
    let mut later = elements.iter().enumerate().skip(1);
    later.find_map(|(index, element)| {
        let Element::Word(word) = element else {
            return None;
        };
        let rest = &elements[index + 1..];
        runtime(word).map(|found| runtime_launch(rest, found, basename(word), unreadable, is_file))
    })
}

/// The files run by a shell command string. Any program may name the script,
/// so only the flags of a known runtime are interpreted.
pub(super) fn shell_launch<'a>(
    words: impl Iterator<Item = &'a str>,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let elements: Vec<_> = words.map(|word| Element::Word(word.to_string())).collect();
    loose_launch(&elements, None, is_file)
}

fn runtime_launch(
    elements: &[Element],
    runtime: Runtime,
    name: &str,
    unreadable: Unreadable,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let mut launch = Launch::default();
    let mut required = runtime.required_subcommand();
    let (mut index, mut subcommand_open) = (0, true);
    let (mut after_flag, mut flags_ended) = (false, false);
    while let Some(element) = elements.get(index) {
        index += 1;
        let word = match element {
            Element::Word(word) => word.as_str(),
            Element::Spread if unreadable == Unreadable::KeepLink => continue,
            // `["--max-old-space-size", String(mb)]`: the flag's value, not the script.
            Element::Unknown
                if after_flag && !flags_ended && unreadable == Unreadable::KeepLink =>
            {
                after_flag = false;
                continue;
            }
            Element::Unknown | Element::Spread => break,
        };
        if !flags_ended {
            if subcommand_open && runtime.is_subcommand(name, word) {
                subcommand_open = false;
                required = required.filter(|required| *required != word);
                after_flag = false;
                continue;
            }
            if word == "--" {
                flags_ended = true;
                continue;
            }
            if word.starts_with('-') || (runtime == Runtime::Shell && word.starts_with('+')) {
                after_flag = false;
                if let Some((flag, value)) = word.split_once('=') {
                    if runtime.is_inline(flag) {
                        break;
                    }
                    if runtime.loads(flag) {
                        launch.loaded.push(value.to_string());
                    }
                } else if runtime.is_inline(word) {
                    // Shell code that is just a script path runs that script.
                    if runtime == Runtime::Shell && unreadable == Unreadable::KeepLink {
                        if let Some(Element::Word(code)) = elements.get(index) {
                            launch.script = Some(code.clone());
                        }
                    }
                    break;
                } else if runtime.takes_value(word) {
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
            // A word that is no file, after a flag this list does not know,
            // is that flag's value.
            if after_flag && !looks_like_file_path(word) && !is_file(word) {
                after_flag = false;
                continue;
            }
        }
        // `bun run build` and `deno task build` name a script, not a file.
        let named = matches!(runtime, Runtime::Bun | Runtime::Deno);
        if required.is_none() && (!named || looks_like_file_path(word)) {
            launch.script = Some(word.to_string());
        }
        break;
    }
    launch
}
