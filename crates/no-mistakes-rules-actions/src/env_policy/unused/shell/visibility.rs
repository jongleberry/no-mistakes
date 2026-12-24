use super::tables::{BASIC_TOOLS, BUILTINS, INTERPRETERS, KEYWORDS, SCRIPT_EXTENSIONS, SHELLS};
use super::ScopeScan;
use crate::download_integrity::words::{self, lead::LEADING, Word};
use std::collections::BTreeSet;

pub(super) fn collect_functions(script: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for line in script.lines() {
        let trimmed = line.trim_start();
        let body = trimmed.strip_prefix("function ").unwrap_or(trimmed);
        if let Some(open) = body.find('(') {
            let name: String = body[..open]
                .chars()
                .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                .collect();
            let rest = body[open..].trim_start_matches('(');
            if !name.is_empty()
                && name.len() == body[..open].trim_end().len()
                && rest.starts_with(')')
            {
                names.insert(name);
            }
        }
    }
    names
}

fn unseen(name: &str, scan: &mut ScopeScan) {
    scan.hide(format!(
        "runs `{name}`, which may read environment variables outside visible code"
    ));
}

fn literal(text: &str) -> bool {
    !text.contains('$') && !text.contains('`') && !text.contains("${{")
}

fn script_like(text: &str) -> bool {
    text.contains('/') || SCRIPT_EXTENSIONS.iter().any(|ext| text.ends_with(ext))
}

pub(super) fn scan_visibility(
    command: &words::Command,
    scan: &mut ScopeScan,
    functions: &BTreeSet<String>,
) {
    let Some((name, at)) = words::command_at(&command.words) else {
        if bare_env(&command.words) {
            scan.hide(
                "runs `env` without a program, which reads the entire environment, so environment readers cannot be proven absent",
            );
        }
        return;
    };
    if !literal(&name) {
        scan.hide("uses a dynamic command name, so environment readers cannot be proven absent");
        return;
    }
    if functions.contains(&name)
        || KEYWORDS.contains(&name.as_str())
        || BUILTINS.contains(&name.as_str())
    {
        return scan_shell_builtin(&name, command, at, scan);
    }
    if BASIC_TOOLS.contains(&name.as_str()) {
        return;
    }
    let args = &command.words[at + 1..];
    if SHELLS.contains(&name.as_str()) {
        return scan_shell_visibility(&name, args, scan);
    }
    if INTERPRETERS.contains(&name.as_str()) {
        return scan_interpreter_visibility(&name, args, scan);
    }
    let raw = &command.words[at].text;
    if script_like(raw) || script_like(&name) {
        return;
    }
    unseen(&name, scan);
}

fn bare_env(words: &[Word]) -> bool {
    let mut index = 0;
    while index < words.len() {
        let text = words[index]
            .text
            .trim_start_matches(['(', '{'])
            .trim_end_matches([')', '}']);
        let assignment = words::is_assignment(&words[index].text);
        if words[index].header || text.is_empty() || assignment || LEADING.contains(&text) {
            index += 1;
            continue;
        }
        let env = text == "env" || text.ends_with("/env");
        if !env && !matches!(text, "sudo" | "xargs") {
            return false;
        }
        index = words::skip_options(if env { "env" } else { text }, words, index + 1);
        // Nothing is left for `env` to start, so it prints what it has.
        if env && index >= words.len() {
            return true;
        }
    }
    false
}

fn scan_shell_builtin(name: &str, command: &words::Command, at: usize, scan: &mut ScopeScan) {
    if matches!(name, "set") && command.words.len() == at + 1 {
        scan.hide(
            "runs `set` without arguments, which reads the entire environment, so environment readers cannot be proven absent",
        );
        return;
    }
    if matches!(name, "export" | "declare" | "typeset")
        && prints_environment(&command.words[at + 1..])
    {
        scan.hide(format!(
            "runs `{name}` in a form that prints the entire environment, so environment readers cannot be proven absent"
        ));
        return;
    }
    if !matches!(name, "." | "source") {
        return;
    }
    let Some(operand) = command.words.get(at + 1) else {
        scan.hide("sources a script without a literal operand, so environment readers cannot be proven absent");
        return;
    };
    if !literal(&operand.text) {
        scan.hide("sources a dynamic script, so environment readers cannot be proven absent");
    }
}

fn prints_environment(args: &[Word]) -> bool {
    let operands = args
        .iter()
        .filter(|word| !word.text.starts_with('-'))
        .count();
    operands == 0
        || args.iter().any(|word| {
            word.text == "-p"
                || word
                    .text
                    .strip_prefix('-')
                    .filter(|body| !body.starts_with('-'))
                    .is_some_and(|body| body.contains('p'))
        })
}

fn first_operand(args: &[Word]) -> Option<&Word> {
    args.iter().find(|word| !word.text.starts_with('-'))
}

fn scan_shell_visibility(name: &str, args: &[Word], scan: &mut ScopeScan) {
    let has_c = args.iter().any(|word| {
        word.text == "-c"
            || word
                .text
                .strip_prefix('-')
                .filter(|body| !body.starts_with('-'))
                .is_some_and(|body| body.contains('c'))
    });
    if has_c {
        return;
    }
    match first_operand(args) {
        Some(word) if literal(&word.text) => {}
        _ => unseen(name, scan),
    }
}

fn scan_interpreter_visibility(name: &str, args: &[Word], scan: &mut ScopeScan) {
    match first_operand(args) {
        Some(word) if literal(&word.text) && script_like(&word.text) => {}
        _ => unseen(name, scan),
    }
}
