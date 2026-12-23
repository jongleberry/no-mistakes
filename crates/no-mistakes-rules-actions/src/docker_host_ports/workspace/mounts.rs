pub(super) enum MountClass {
    /// A writable workspace bind mount, with its parsed host source.
    Workspace(String),
    Quiet,
    Unknown(String),
}

pub(super) fn classify_volume(spec: &str) -> MountClass {
    let mut parts = spec.split(':');
    let source = parts.next().unwrap_or_default();
    if parts.clone().next().is_none() {
        return MountClass::Quiet;
    }
    let readonly = parts.nth(1).is_some_and(|options| {
        options
            .split(',')
            .any(|option| matches!(option, "ro" | "readonly"))
    });
    classify_source(source, readonly)
}

pub(super) fn classify_mount(spec: &str) -> MountClass {
    let mut kind = None;
    let mut source = None;
    let mut readonly = false;
    for field in spec.split(',') {
        let (key, value) = field.split_once('=').unwrap_or((field, "true"));
        match key {
            "type" => kind = Some(value),
            "source" | "src" => source = Some(value),
            "readonly" | "ro" => readonly = value != "false",
            _ => {}
        }
    }
    match kind {
        Some("bind") => classify_source(source.unwrap_or_default(), readonly),
        Some("volume" | "tmpfs" | "image" | "npipe") | None => MountClass::Quiet,
        Some(other) => MountClass::Unknown(format!(
            "uses Docker mount type `{other}`, which this check cannot classify. Use `type=bind` or `type=volume` explicitly."
        )),
    }
}

fn classify_source(source: &str, readonly: bool) -> MountClass {
    if source.is_empty() || readonly {
        return MountClass::Quiet;
    }
    if relative_escapes(source) {
        return MountClass::Unknown(
            "uses a relative bind-mount source with `..`, so whether it resolves inside the workspace depends on the step working directory. Use an explicit workspace path.".to_string(),
        );
    }
    if let Some(tail) = workspace_tail(source) {
        return if tail_escapes(tail) {
            MountClass::Unknown(
                "uses a workspace-prefixed bind-mount source with `..`, so whether it resolves inside the workspace cannot be proven. Use an explicit workspace path without parent segments.".to_string(),
            )
        } else {
            MountClass::Workspace(source.to_string())
        };
    }
    if is_workspace_source(source) {
        return MountClass::Workspace(source.to_string());
    }
    if source.starts_with(['/', '~']) {
        return MountClass::Unknown(
            "uses an absolute or home-relative bind-mount source, so whether it resolves inside the workspace cannot be proven. Use an explicit workspace variable or a named volume.".to_string(),
        );
    }
    if source.contains('$') || source.contains('`') {
        return MountClass::Unknown(
            "uses a dynamic bind-mount source, so the workspace cannot be ruled out. Use a literal workspace path or a named volume.".to_string(),
        );
    }
    MountClass::Quiet
}

fn is_workspace_source(source: &str) -> bool {
    let source = source.trim();
    source == "."
        || source.starts_with("./") && !source.split('/').any(|part| part == "..")
        || relative_nested(source)
}

fn workspace_tail(source: &str) -> Option<&str> {
    let source = source.trim();
    for prefix in [
        "$PWD",
        "${PWD}",
        "$(pwd)",
        "`pwd`",
        "$GITHUB_WORKSPACE",
        "${GITHUB_WORKSPACE}",
        "${{github.workspace}}",
    ] {
        if source == prefix {
            return Some("");
        }
        if let Some(tail) = source
            .strip_prefix(prefix)
            .and_then(|tail| tail.strip_prefix('/'))
        {
            return Some(tail);
        }
    }
    None
}

fn tail_escapes(tail: &str) -> bool {
    let mut depth = 0usize;
    for part in tail.split('/') {
        match part {
            "" | "." => {}
            ".." if depth == 0 => return true,
            ".." => depth -= 1,
            _ => depth += 1,
        }
    }
    false
}

fn relative_nested(source: &str) -> bool {
    !source.starts_with(['/', '~', '$']) && source.contains('/')
}

fn relative_escapes(source: &str) -> bool {
    !source.starts_with(['/', '~', '$']) && source.split('/').any(|part| part == "..")
}
