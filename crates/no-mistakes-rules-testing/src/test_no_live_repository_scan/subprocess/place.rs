use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Directory {
    Allowed,
    Live,
    Unresolved,
}

pub fn owned_shift(
    base: Directory,
    wrapped: Option<&str>,
    shell: &[Option<&str>],
) -> Option<String> {
    if base != Directory::Allowed {
        return None;
    }
    if let Some(dir) = wrapped {
        return Some(format!("in `{dir}`"));
    }
    let mut changes = shell.iter().flatten();
    let first = changes.next()?;
    let mut shift = format!("after `cd {first}`");
    for dir in changes {
        let _ = write!(shift, " or `cd {dir}`");
    }
    Some(shift)
}

pub fn live_message(callee: &str, label: &str, shift: Option<String>, conditional: bool) -> String {
    let verb = if conditional { "may run" } else { "runs" };
    match shift {
        Some(dir) => format!(
            "live repository scan: `{callee}` {verb} `{label}` {dir}, and a test root reaches it. `analyzers` names that command. Fix: run it in static CI, or remove that directory change so the owned `cwd` stays the scan root."
        ),
        None => format!(
            "live repository scan: `{callee}` {verb} `{label}` against the working directory, and a test root reaches it. `analyzers` names that command, and this call passes no owned `cwd`. Fix: run it in static CI, or set `cwd` to a fixtures path or an mkdtemp directory the test owns."
        ),
    }
}

pub fn shell_place(dir: &str, fixture_dirs: &[&str], base: Directory) -> Directory {
    if dir.is_empty() || dir.contains(['$', '`']) {
        return Directory::Unresolved;
    }
    let absolute = dir.starts_with(['/', '\\']);
    let segments: Vec<&str> = dir
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty() && *segment != ".")
        .collect();
    if segments.is_empty() {
        return if absolute { Directory::Live } else { base };
    }
    if segments.contains(&"..") {
        return if segments.iter().all(|segment| *segment == "..") && base != Directory::Allowed {
            Directory::Live
        } else {
            Directory::Unresolved
        };
    }
    if segments
        .iter()
        .any(|segment| fixture_dirs.contains(segment))
    {
        Directory::Allowed
    } else {
        Directory::Live
    }
}
