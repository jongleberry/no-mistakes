//! Reading words that any program may stand in front of.

use super::super::resolve::{has_script_extension, looks_like_file_path};
use super::super::runtime::{basename, runtime, Runtime};
use super::flag::{consume_flag, is_force};
use super::folder::{FlatCd, Folder};
use super::head::{after_runner, is_runner, program, runner_prefix};
use super::words::update_quote;
use super::{Element, Launch};

/// The files run by a shell command string. Any program may name the script,
/// so only the flags of a package runner, wrapper or known runtime are interpreted.
pub(in super::super) fn shell_launch(
    elements: Vec<Element>,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let has_nesting = elements.iter().any(|element| match element {
        Element::Substitution(_) => true,
        Element::Word(word) => word.contains(['(', '`']),
        _ => false,
    });
    let (substitutions, outer): (Vec<_>, Vec<_>) = elements
        .into_iter()
        .partition(|element| matches!(element, Element::Substitution(_)));
    let (start, folder) = runner_prefix(&outer, is_file);
    let mut launch = loose_launch(&outer[start..], None, folder, !has_nesting, is_file);
    for element in substitutions {
        if let Element::Substitution(inner) = element {
            launch.run_also(shell_launch(inner, is_file));
        }
    }
    launch
}

/// The first word naming a file that a runtime would run, with only the flags
/// of a package runner, wrapper or known runtime interpreted. A folder, `outer`
/// or one a flag names, ends at the first shell operator. On a flat command
/// line (no `(`, `$(`, or backtick), `cd` or `pushd` is not followed: any
/// launchable script in a later command is reported as unreadable.
pub(super) fn loose_launch(
    elements: &[Element],
    mut current: Option<Runtime>,
    mut outer: Folder,
    track_cd: bool,
    is_file: &dyn Fn(&str) -> bool,
) -> Launch {
    let mut done = Launch::default();
    let mut launch = Launch::default();
    let (mut index, mut after_flag, mut installing, mut direct) = (0, false, false, true);
    let (mut quote, mut cd) = (None, FlatCd::new(track_cd));
    while let Some(element) = elements.get(index) {
        index += 1;
        let word = match element {
            Element::Word(word) => word.as_str(),
            Element::Spread => continue,
            Element::Operator => {
                done.add(finish_command(launch, &outer, cd.active));
                launch = Launch::default();
                cd.end_command();
                let (skip, next_outer) = runner_prefix(&elements[index..], is_file);
                index += skip;
                (outer, after_flag, installing, quote) = (next_outer, false, false, None);
                (current, direct) = (None, true);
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
        if cd.observe(word) {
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
            direct = false;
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
        if is_command_prefix(direct, word) {
            after_flag = false;
            continue;
        }
        after_flag = false;
        let token = unquoted_token(word, quoted, quote);
        installing |= current == Some(Runtime::Deno) && token == "install";
        let found = runtime(basename(token));
        let path = outer.path(&launch.folder.path(token));
        if is_launchable(cd.active, current, direct, token)
            && looks_like_file_path(token)
            && (found.is_none() || is_file(&path))
        {
            launch.script = Some(token.to_string());
            break;
        }
        direct = false;
        current = found.or(current);
    }
    done.add(finish_command(launch, &outer, cd.active));
    done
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
    let clean = word.trim_start_matches('(');
    let (name, last) = program(elements, word_index, clean);
    let candidate = outer.path(&folder.path(clean));
    (is_runner(name) && !(looks_like_file_path(clean) && is_file(&candidate)))
        .then(|| after_runner(name, elements, last + 1, true))
}

fn finish_command(mut launch: Launch, outer: &Folder, saw_cd: bool) -> Launch {
    if saw_cd {
        launch.folder = Folder::Unreadable;
    }
    launch.moved(outer)
}

fn is_command_prefix(direct: bool, word: &str) -> bool {
    direct && matches!(word, "exec" | "nohup" | "sudo" | "{")
}

fn unquoted_token(word: &str, was_quoted: bool, quote: Option<char>) -> &str {
    if was_quoted || quote.is_some() {
        word
    } else {
        word.trim_end_matches(')')
    }
}

fn is_launchable(cd_active: bool, current: Option<Runtime>, direct: bool, word: &str) -> bool {
    !cd_active || current.is_some() || direct || has_script_extension(word)
}

fn is_substitution(word: &str) -> bool {
    let word = word.trim_matches('"');
    (word.starts_with("$(") && word.ends_with(')'))
        || (word.starts_with('`') && word.ends_with('`'))
}
