//! Reading words that any program may stand in front of.

use super::super::resolve::looks_like_file_path;
use super::super::runtime::{basename, runtime, Runtime};
use super::flag::{is_force, loose_flag, Flag};
use super::folder::Folder;
use super::head::{after_runner, is_runner, program, runner_prefix};
use super::words::update_quote;
use super::{Element, Launch};

/// The files run by a shell command string. Any program may name the script,
/// so only the flags of a package runner or a known runtime are interpreted.
pub(in super::super) fn shell_launch(
    elements: Vec<Element>,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let (substitutions, outer): (Vec<_>, Vec<_>) = elements
        .into_iter()
        .partition(|element| matches!(element, Element::Substitution(_)));
    let (start, folder) = runner_prefix(&outer, is_file);
    let mut launch = loose_launch(&outer[start..], None, folder, is_file);
    for element in substitutions {
        if let Element::Substitution(inner) = element {
            launch.run_also(shell_launch(inner, is_file));
        }
    }
    launch
}

/// The first word naming a file that a runtime would run, with only the flags
/// of a package runner, wrapper or known runtime interpreted. A folder, `outer`
/// or one a flag names, ends at the first shell operator: the next command
/// starts where the launch did.
pub(super) fn loose_launch(
    elements: &[Element],
    mut current: Option<Runtime>,
    mut outer: Folder,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let mut done = Launch::default();
    let mut launch = Launch::default();
    let (mut index, mut after_flag, mut installing) = (0, false, false);
    let (mut quote, mut saw_cd, mut command_start, mut skip_dir_args) = (None, false, true, false);
    while let Some(element) = elements.get(index) {
        index += 1;
        let word = match element {
            Element::Word(word) => word.as_str(),
            Element::Spread => continue,
            Element::Operator => {
                done.add(finish_command(launch, &outer, saw_cd));
                launch = Launch::default();
                let (skip, next_outer) = runner_prefix(&elements[index..], is_file);
                index += skip;
                (outer, after_flag, installing, quote) = (next_outer, false, false, None);
                (command_start, skip_dir_args, current) = (true, false, None);
                continue;
            }
            Element::Unknown if after_flag => {
                after_flag = false;
                continue;
            }
            Element::Unknown | Element::Substitution(_) => break,
        };
        let quoted = quote.is_some();
        update_quote(&mut quote, word);
        if starts_dir_change(word, &mut command_start) {
            (saw_cd, skip_dir_args) = (true, true);
        }
        if skip_dir_args {
            continue;
        }
        if current.is_some_and(|runtime| is_force(runtime, installing, word)) {
            continue;
        }
        // `--rcfile x` and `-o pipefail`: the value is not the script.
        let shell_value = current == Some(Runtime::Shell) && Runtime::Shell.takes_value(word);
        if shell_value && matches!(elements.get(index), Some(Element::Word(_))) {
            (index, after_flag) = (index + 1, false);
            continue;
        }
        if word == "--" {
            after_flag = false;
            continue;
        }
        if word.starts_with('-') {
            let next = elements.get(index);
            if !consume_flag(
                current,
                word,
                next,
                &mut launch,
                &mut index,
                &mut after_flag,
            ) {
                break;
            }
            continue;
        }
        // An assignment such as `NODE_ENV=test` sets the environment. What a
        // substitution prints cannot be read; its own commands are read apart.
        if word.contains('=') || is_substitution(word) {
            after_flag = false;
            continue;
        }
        let eligible = current.is_none() && !after_flag && !quoted && quote.is_none();
        if let Some((next, own)) = mid_command_runner(
            elements,
            index - 1,
            eligible,
            &outer,
            &launch.folder,
            is_file,
        ) {
            outer = outer.then(own);
            index = next;
            continue;
        }
        after_flag = false;
        installing |= current == Some(Runtime::Deno) && word == "install";
        let found = runtime(basename(word));
        let path = outer.path(&launch.folder.path(word));
        if looks_like_file_path(word) && (found.is_none() || is_file(&path)) {
            launch.script = Some(word.to_string());
            break;
        }
        current = found.or(current);
    }
    done.add(finish_command(launch, &outer, saw_cd));
    done
}

fn consume_flag(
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

fn mid_command_runner(
    elements: &[Element],
    word_index: usize,
    eligible: bool,
    outer: &Folder,
    folder: &Folder,
    is_file: &dyn Fn(&str) -> bool,
) -> Option<(usize, Folder)> {
    let Some(Element::Word(word)) = eligible.then(|| elements.get(word_index)).flatten() else {
        return None;
    };
    let (name, last) = program(elements, word_index, word);
    let candidate = outer.path(&folder.path(word));
    (is_runner(name) && !(looks_like_file_path(word) && is_file(&candidate)))
        .then(|| after_runner(name, elements, last + 1))
}

/// Whether `word` starts a `cd` or `pushd` command, looking past shell
/// keywords, group openers and leading assignments.
fn starts_dir_change(word: &str, command_start: &mut bool) -> bool {
    if !*command_start {
        return false;
    }
    let trimmed = word.trim_start_matches(['(', '{']);
    if trimmed.is_empty()
        || word.contains('=')
        || matches!(
            trimmed,
            "then" | "do" | "else" | "elif" | "if" | "while" | "until"
        )
    {
        return false;
    }
    *command_start = false;
    matches!(trimmed, "cd" | "pushd")
}

/// A folder flag after `cd` or `pushd` cannot be resolved without following it.
fn finish_command(mut launch: Launch, outer: &Folder, saw_cd: bool) -> Launch {
    if saw_cd && (!matches!(outer, Folder::Same) || !matches!(launch.folder, Folder::Same)) {
        launch.folder = Folder::Unreadable;
    }
    launch.moved(outer)
}

/// Whether the whole word is a `$(…)` or backtick substitution.
fn is_substitution(word: &str) -> bool {
    let word = word.trim_matches('"');
    (word.starts_with("$(") && word.ends_with(')'))
        || (word.starts_with('`') && word.ends_with('`'))
}
