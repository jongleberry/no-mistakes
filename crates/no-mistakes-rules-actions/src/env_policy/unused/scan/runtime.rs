use crate::workflow_script_paths::scripts::WorkingDir;

pub(super) fn working_dir(raw: &str) -> WorkingDir {
    if raw.contains("${{") || raw.contains('$') {
        return WorkingDir::Dynamic(raw.to_string());
    }
    if raw.starts_with('/') || raw.starts_with('~') || raw.starts_with("../") {
        return WorkingDir::OutsideRepo;
    }
    WorkingDir::Known(
        raw.trim_start_matches("./")
            .trim_end_matches('/')
            .to_string(),
    )
}

pub(super) enum RunShell {
    Posix,
    PowerShell,
    Python,
    Default,
    Opaque(String),
}

pub(super) fn run_shell(raw: Option<&str>) -> RunShell {
    let Some(raw) = raw else {
        return RunShell::Default;
    };
    let first = raw.split_whitespace().next().unwrap_or_default();
    let base = first
        .trim_matches('"')
        .trim_matches('\'')
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(first)
        .trim_end_matches(".exe")
        .to_ascii_lowercase();
    match base.as_str() {
        "sh" | "bash" | "zsh" | "dash" | "ksh" | "ash" | "mksh" => RunShell::Posix,
        "pwsh" | "powershell" => RunShell::PowerShell,
        "python" | "python3" => RunShell::Python,
        "" => RunShell::Default,
        _ => RunShell::Opaque(raw.to_string()),
    }
}
