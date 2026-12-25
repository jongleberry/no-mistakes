//! Which files a command runs, from its words in order.

use super::resolve::looks_like_file_path;
use super::runtime::{basename, runtime, Runtime};

mod flag;
mod folder;
mod head;
mod loose;
mod runners;
#[cfg(test)]
mod tests;
mod words;
use flag::{is_force, read_flag, Flag};
pub(super) use folder::is_folder_flag;
use folder::Folder;
use head::{after_runner, head, Head};
use loose::loose_launch;
pub(super) use loose::shell_launch;
pub(super) use words::ShellWords;

/// One word of a command.
pub(super) enum Element {
    Word(String),
    /// A value that cannot be read statically.
    Unknown,
    Spread,
    /// Where one shell command ends; only command strings have one.
    Operator,
    /// The words of a `$(…)` or backtick substitution, after all the others.
    Substitution(Vec<Element>),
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
    /// Modules and configs the runtime loads besides the script, and the
    /// scripts of substitutions.
    pub(super) loaded: Vec<String>,
    /// Files named under a folder that cannot be read.
    pub(super) unreadable: Vec<String>,
    /// Where a flag moved the launch; applied before the launch is returned.
    folder: Folder,
}

/// The files run by an argument array, whose first element is the command.
pub(super) fn argv_launch(
    elements: &[Element],
    unreadable: Unreadable,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let (head, folder, at) = head(elements, is_file);
    let is_file = |token: &str| is_file(&folder.path(token));
    // Where an unknown program may stand in front of the runtime.
    let wrapped = || wrapped_launch(elements, at.max(1), unreadable, &is_file);
    let launch = match head {
        Head::Runtime(runtime, name, start) => {
            runtime_launch(&elements[start..], runtime, name, unreadable, &is_file)
        }
        Head::Script(script) => wrapped()
            .filter(|_| !is_file(script))
            .unwrap_or_else(|| Launch::script(Some(script.to_string()))),
        Head::Unreadable(start) if unreadable == Unreadable::KeepLink => {
            wrapped_launch(elements, start, unreadable, &is_file).unwrap_or_else(|| {
                loose_launch(
                    &elements[start..],
                    Some(Runtime::Node),
                    Folder::Same,
                    &is_file,
                )
            })
        }
        Head::Nothing => wrapped().unwrap_or_default(),
        Head::Unreadable(_) => Launch::default(),
    };
    folder.apply(launch)
}

impl Launch {
    pub(super) fn script(script: Option<String>) -> Self {
        Self {
            script,
            ..Self::default()
        }
    }
}

/// `c8 node x.ts` and `bundle exec ruby x.rb`: in a `Bun.spawn` array an
/// unlisted program in front of a known runtime runs what follows it.
fn wrapped_launch(
    elements: &[Element],
    from: usize,
    unreadable: Unreadable,
    is_file: &dyn Fn(&str) -> bool,
) -> Option<Launch> {
    if unreadable != Unreadable::KeepLink {
        return None;
    }
    let mut later = elements.iter().enumerate().skip(from);
    later.find_map(|(index, element)| {
        let Element::Word(word) = element else {
            return None;
        };
        // A runner that changes the folder is read as a whole.
        let moves = after_runner(basename(word), elements, index + 1).1;
        if !matches!(moves, Folder::Same) && runtime(word).is_none() {
            return Some(argv_launch(&elements[index..], unreadable, is_file));
        }
        let rest = &elements[index + 1..];
        runtime(word).map(|found| runtime_launch(rest, found, basename(word), unreadable, is_file))
    })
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
    let mut installing = false;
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
            Element::Unknown | Element::Spread | Element::Operator | Element::Substitution(_) => {
                break
            }
        };
        if !flags_ended {
            if subcommand_open && runtime.is_subcommand(name, word) {
                subcommand_open = false;
                installing = word == "install";
                required = required.filter(|required| *required != word);
                after_flag = false;
                continue;
            }
            if is_force(runtime, installing, word) {
                continue;
            }
            if word == "--" {
                flags_ended = true;
                continue;
            }
            if runtime.is_flag(word) {
                let flag = read_flag(runtime, word, elements.get(index), unreadable, &mut launch);
                after_flag = flag == Flag::Unknown;
                match flag {
                    Flag::Stop => break,
                    Flag::SkipValue => index += 1,
                    Flag::Unknown | Flag::Read => {}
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
        if runs_a_file(runtime, required, word) {
            launch.script = Some(word.to_string());
        }
        break;
    }
    std::mem::take(&mut launch.folder).apply(launch)
}

/// Whether the runtime runs `word`, the first word that is no flag or value.
fn runs_a_file(runtime: Runtime, required: Option<&str>, word: &str) -> bool {
    // `bun run build` and `deno task build` name a script, not a file.
    let named = matches!(runtime, Runtime::Bun | Runtime::Deno);
    required.is_none() && (!named || looks_like_file_path(word))
}
