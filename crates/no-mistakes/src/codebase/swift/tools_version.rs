pub(crate) fn tools_version_directive(source: &str) -> Option<&str> {
    source.lines().next().and_then(|line| {
        let line = line.trim();
        let version = line
            .strip_prefix("//")?
            .trim_start()
            .strip_prefix("swift-tools-version:")?
            .trim();
        (!version.is_empty()).then_some(version)
    })
}
