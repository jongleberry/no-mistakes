use super::ScopeScan;
use crate::download_integrity::words::{self, Word};

mod builtins;
mod heredoc;
mod nested;
mod tables;
mod visibility;
use builtins::scan_variable_builtins;
use heredoc::scan_heredoc_bodies;
use nested::scan_shell_command;
use visibility::{collect_functions, scan_visibility};

pub(crate) fn scan_posix_script(script: &str, scan: &mut ScopeScan) {
    scan_nested(script, scan, 0);
}

pub(super) fn scan_nested(script: &str, scan: &mut ScopeScan, depth: usize) {
    scan_nested_impl(script, scan, depth);
}

fn scan_nested_impl(script: &str, scan: &mut ScopeScan, depth: usize) {
    if depth >= 4 {
        scan.hide("shell expansions nest more than 4 levels deep, so environment readers cannot be proven");
        return;
    }
    let parsed = if scan.literal_backslash {
        words::parse_variadics_step(script, true)
    } else {
        words::parse_bourne_variadics(script)
    };
    if parsed.unterminated_quote || parsed.unterminated_substitution || parsed.unterminated_heredoc
    {
        scan.hide("shell syntax cannot be parsed completely, so environment readers cannot be proven absent");
    }
    scan_heredoc_bodies(script, &parsed, scan);
    if !parsed.arithmetic_ranges.is_empty() {
        scan.hide(
            "uses an arithmetic command, whose bare variable reads cannot be proven statically",
        );
    }
    let functions = collect_functions(script);
    for command in &parsed.commands {
        let hidden = scan_interpreter(command, scan, depth);
        scan_variable_builtins(&command.words, scan);
        if !hidden {
            scan_visibility(command, scan, &functions);
        }
        for word in &command.words {
            scan_word(word, scan);
        }
    }
    for (_, _, body) in &parsed.substitutions {
        scan_nested(body, scan, depth + 1);
    }
}

fn scan_interpreter(command: &words::Command, scan: &mut ScopeScan, depth: usize) -> bool {
    let Some((name, at)) = words::command_at(&command.words) else {
        return false;
    };
    if name == "eval" {
        scan.hide("invokes `eval`, whose runtime environment reads cannot be analyzed");
        return true;
    }
    if matches!(
        name.as_str(),
        "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh"
    ) {
        scan_shell_command(&name, command, at, scan, depth);
    }
    let args = &command.words[at + 1..];
    let has = |flags: &[&str]| {
        args.iter().any(|word| {
            flags.contains(&word.text.as_str())
                || flags.iter().any(|flag| {
                    flag.starts_with("--") && word.text.starts_with(&format!("{flag}="))
                })
        })
    };
    let opaque = match name.as_str() {
        "node" | "ts-node" | "tsx" if has(&["-e", "--eval", "-p", "--print"]) => {
            Some(("inline JavaScript", name))
        }
        "python" | "python3" if has(&["-c", "-m"]) => Some(("inline or module Python", name)),
        "ruby" if has(&["-e"]) => Some(("inline Ruby", name)),
        "perl" if has(&["-e", "-E"]) => Some(("inline Perl", name)),
        _ => None,
    };
    if let Some((kind, interpreter)) = opaque {
        scan.hide(format!(
            "runs {kind} through `{interpreter}`, whose environment reads cannot be analyzed"
        ));
        return true;
    }
    false
}

fn scan_word(word: &Word, scan: &mut ScopeScan) {
    if word.text.contains("$((") || word.text.contains("((") {
        scan.hide(
            "uses arithmetic expansion or an arithmetic shell form, whose bare variable reads cannot be proven statically",
        );
    }
    for &(start, len) in &word.parameter_expansions {
        let Some(reference) = word.text.get(start..start + len) else {
            scan.hide("uses a shell expansion whose bounds cannot be mapped, so environment readers cannot be proven absent");
            continue;
        };
        scan_reference(reference, scan);
    }
}

fn scan_reference(reference: &str, scan: &mut ScopeScan) {
    if reference.starts_with("${{") {
        return;
    }
    if reference.starts_with("$((") {
        scan.hide(
            "uses arithmetic expansion, whose bare variable reads cannot be proven statically",
        );
        return;
    }
    if let Some(body) = reference
        .strip_prefix("${")
        .and_then(|body| body.strip_suffix('}'))
    {
        classify_braced(body, scan);
        return;
    }
    if let Some(name) = reference.strip_prefix('$') {
        if !name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || ch == '_') {
            scan.reader(name.to_string());
        }
    }
}

pub(super) fn classify_braced(body: &str, scan: &mut ScopeScan) {
    if body.starts_with('!') {
        scan.hide("uses indirect shell expansion, so environment readers cannot be proven absent");
        return;
    }
    let body = body.strip_prefix('#').unwrap_or(body);
    let name_len = body
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .count();
    if name_len == 0 {
        return;
    }
    let name: String = body.chars().take(name_len).collect();
    scan.reader(name);
}

mod powershell;
pub(crate) use powershell::{
    scan_invocations, scan_powershell_script, scan_powershell_script_lenient,
};
