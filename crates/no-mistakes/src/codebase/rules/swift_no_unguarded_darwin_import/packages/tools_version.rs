use regex::Regex;
use std::sync::LazyLock;

static DIRECTIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^[ \t]*//[ \t]*(?i:swift-tools-version):([^;\r\n]+)")
        .expect("valid Swift tools-version directive regex")
});

static VERSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"\A([0-9]+)\.([0-9]+)(?:\.[0-9]+)?(?:-[A-Za-z0-9]+(?:\.[A-Za-z0-9]+)*)?(?:\+[A-Za-z0-9]+(?:\.[A-Za-z0-9]+)*)?\z",
    )
    .expect("valid Swift tools-version specifier regex")
});

pub(super) fn supports_single_target_root(source: &str) -> bool {
    DIRECTIVE
        .captures_iter(source)
        .find_map(|capture| {
            let version = parse_version(capture.get(1)?.as_str().trim())?;
            let prefix = source.get(..capture.get(0)?.start())?;
            let minimum = if prefix.trim().is_empty() {
                (5, 9)
            } else {
                (6, 0)
            };
            Some(version >= minimum)
        })
        .unwrap_or(false)
}

fn parse_version(version: &str) -> Option<(u32, u32)> {
    let captures = VERSION.captures(version)?;
    Some((
        captures.get(1)?.as_str().parse().ok()?,
        captures.get(2)?.as_str().parse().ok()?,
    ))
}
