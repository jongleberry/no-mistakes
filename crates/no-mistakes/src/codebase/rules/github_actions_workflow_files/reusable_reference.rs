pub(in crate::codebase::rules) fn canonical_local_call_target(target: &str) -> bool {
    target
        .strip_prefix("./.github/workflows/")
        .is_some_and(canonical_workflow_filename)
}

pub(in crate::codebase::rules) fn canonical_local_or_repo_call_target(target: &str) -> bool {
    target
        .strip_prefix("./.github/workflows/")
        .or_else(|| target.strip_prefix("$/.github/workflows/"))
        .is_some_and(canonical_workflow_filename)
}

pub(in crate::codebase::rules) fn canonical_remote_call_target(target: &str) -> bool {
    let Some((path, reference)) = target.rsplit_once('@') else {
        return false;
    };
    if !valid_remote_reference(reference) || path.contains('@') {
        return false;
    }
    let mut segments = path.split('/');
    let valid = matches!(
        (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ),
        (Some(owner), Some(repository), Some(".github"), Some("workflows"), Some(filename))
            if valid_remote_owner(owner)
                && valid_remote_repository(repository)
                && canonical_workflow_filename(filename)
    );
    valid && segments.next().is_none()
}

pub(in crate::codebase::rules) fn valid_remote_owner(owner: &str) -> bool {
    !owner.is_empty()
        && owner.len() <= 39
        && !owner.starts_with('-')
        && !owner.ends_with('-')
        && !owner.contains("--")
        && owner
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

pub(in crate::codebase::rules) fn valid_remote_repository(repository: &str) -> bool {
    !repository.is_empty()
        && repository.len() <= 100
        && !matches!(repository, "." | "..")
        && repository
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

pub(in crate::codebase::rules) fn valid_remote_reference(reference: &str) -> bool {
    !reference.is_empty()
        && reference != "@"
        && !reference.contains("${{")
        && !reference.starts_with(['/', '.'])
        && !reference.ends_with(['/', '.'])
        && !reference.contains([' ', '~', '^', ':', '?', '*', '[', '\\'])
        && !reference.contains("..")
        && !reference.contains("@{")
        && !reference.contains("//")
        && !reference
            .split('/')
            .any(|component| component.starts_with('.') || component.ends_with(".lock"))
        && reference.bytes().all(|byte| byte >= 0x20 && byte != 0x7f)
}

fn canonical_workflow_filename(filename: &str) -> bool {
    !filename.is_empty()
        && !filename.contains(['/', '\\'])
        && (filename.ends_with(".yml") || filename.ends_with(".yaml"))
}
