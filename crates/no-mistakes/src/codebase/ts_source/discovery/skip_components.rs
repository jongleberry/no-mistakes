fn has_skipped_component(
    rel: &Path,
    include_builtin: bool,
    extra: impl Fn(&str) -> bool,
) -> bool {
    if let Some(bytes) = no_mistakes_invocation::platform::path::plain_os_path_bytes(rel) {
        return bytes.split(|byte| *byte == b'/').any(|name| {
            (include_builtin && is_builtin_skip_bytes(name))
                || std::str::from_utf8(name).is_ok_and(&extra)
        });
    }
    rel.components().any(|component| {
        component.as_os_str().to_str().is_some_and(|name| {
            (include_builtin && is_builtin_skip_bytes(name.as_bytes())) || extra(name)
        })
    })
}

fn is_builtin_skip_bytes(name: &[u8]) -> bool {
    matches!(name.len(), 4 | 5 | 6 | 8 | 12)
        && SKIP_DIRS.iter().any(|dir| dir.as_bytes() == name)
}

