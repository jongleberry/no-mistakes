use super::{paths::unanalyzable, ScriptHit, WorkingDir};
use crate::download_integrity::words;

mod bash_scope;
mod groups;
mod options;
pub(super) use bash_scope::BashScope;
pub(super) use groups::{mask_shell_delimiters, pipeline_groups};
pub(super) use options::{enables_monitor, pipeline_setting, uncertain_pipeline};

pub(super) fn control_depth(words: &[words::Word]) -> (usize, usize) {
    let mut opens = 0;
    let mut closes = 0;
    for word in words {
        match word.text.as_str() {
            "if" | "while" | "until" | "for" | "case" => opens += 1,
            "fi" | "done" | "esac" => closes += 1,
            _ => {}
        }
    }
    (opens, closes)
}

// GitHub Actions splits `shell:` templates with .NET's `ProcessStartInfo.Arguments`
// (CommandLineToArgvW double-quote + backslash-before-quote rules; apostrophes and
// non-quote Windows `\` stay literal). POSIX shell parsers (`words::parse`,
// `split_quoted_words`) mangle Windows paths and single quotes, and no workspace
// crate implements .NET/Windows argv splitting.
pub(super) fn shell_tokens(shell: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut started = false;
    let mut in_quotes = false;
    let mut chars = shell.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            let mut slashes = 1usize;
            while chars.peek() == Some(&'\\') {
                chars.next();
                slashes += 1;
            }
            if chars.peek() == Some(&'"') {
                current.extend(std::iter::repeat_n('\\', slashes / 2));
                if slashes % 2 == 1 {
                    chars.next();
                    current.push('"');
                }
            } else {
                current.extend(std::iter::repeat_n('\\', slashes));
            }
            started = true;
            continue;
        }
        if ch == '"' {
            in_quotes = !in_quotes;
            started = true;
            continue;
        }
        if ch.is_whitespace() && !in_quotes {
            if started {
                words.push(std::mem::take(&mut current));
                started = false;
            }
        } else {
            current.push(ch);
            started = true;
        }
    }
    if started {
        words.push(current);
    }
    words
}

pub(super) fn shell_base(shell: &str) -> String {
    let tokens = shell_tokens(shell);
    let token = tokens.first().map(String::as_str).unwrap_or(shell);
    token
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(token)
        .to_string()
}

pub(super) fn shell_invocation_options(shell: &str) -> Vec<String> {
    shell_tokens(shell)
        .into_iter()
        .skip(1)
        .take_while(|arg| arg != "{0}")
        .collect()
}

fn known_shell(name: &str) -> bool {
    matches!(
        name,
        "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh" | "pwsh" | "powershell"
    )
}

pub(super) fn syntax_abstention(parsed: &words::Parse) -> Option<&'static str> {
    if parsed.unterminated_heredoc {
        return Some("an unterminated here-document");
    }
    if parsed.unterminated_quote {
        return Some("an unterminated quote");
    }
    parsed
        .unterminated_substitution
        .then_some("an unterminated shell expansion")
}

pub fn scan_run(
    script: &str,
    shell: Option<&str>,
    initial_dir: WorkingDir,
    script_dirs: &[String],
) -> Vec<ScriptHit> {
    scan_run_on(script, shell, initial_dir, script_dirs, true)
}

/// `scan_run` for a job whose runner may not start a Bourne shell.
pub fn scan_run_on(
    script: &str,
    shell: Option<&str>,
    initial_dir: WorkingDir,
    script_dirs: &[String],
    assume_bourne: bool,
) -> Vec<ScriptHit> {
    if let Some(name) = shell.map(shell_base).filter(|name| !known_shell(name)) {
        return vec![unanalyzable(
            1,
            name.clone(),
            format!(
                "runs with shell `{name}`, which this check cannot parse, so repository scripts in the step were not checked against workflow path filters. Use a shell this check parses."
            ),
        )];
    }
    super::scan_script_in_shell(script, initial_dir, script_dirs, shell, assume_bourne)
}

pub fn scan_run_all(
    script: &str,
    shell: Option<&str>,
    initial_dir: WorkingDir,
    assume_bourne: bool,
) -> Vec<ScriptHit> {
    if let Some(name) = shell.map(shell_base).filter(|name| !known_shell(name)) {
        return vec![unanalyzable(
            1,
            name.clone(),
            format!("runs with shell `{name}`, which this check cannot parse, so invoked files could not be identified. Use a shell this check parses."),
        )];
    }
    super::scan_all_scripts_in_shell(script, initial_dir, shell, assume_bourne)
}

#[cfg(test)]
mod tests;
