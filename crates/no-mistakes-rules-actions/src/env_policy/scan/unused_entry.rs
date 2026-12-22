use crate::env_policy::unused::ScopeScan;
use crate::env_policy::UnusedPolicy;

pub(super) fn message(
    rel: &str,
    scope: &str,
    name: &str,
    unused: Option<&UnusedPolicy>,
    scan: Option<&ScopeScan>,
    shadowed: bool,
) -> Option<(String, bool)> {
    let (unused, scan) = unused.zip(scan)?;
    if shadowed {
        return Some((
            format!(
                "{rel}: {scope} env `{name}` is shadowed by a nested `env` entry, so which definition a reader uses cannot be proven. Rename the shadowing variable or write the reference through a distinct name."
            ),
            true,
        ));
    }
    if unused.allow.contains(name) || scan.readers.contains(name) {
        return None;
    }
    if scan.opaque.is_empty() {
        Some((
            format!(
                "{rel}: {scope} sets env `{name}`, but no step, action input, or tracked script in its scope reads it. Remove `{name}` or read it explicitly; add it to `unused.allow` only when a configured tool reads it outside visible code."
            ),
            false,
        ))
    } else {
        Some((
            format!(
                "{rel}: {scope} env `{name}` may be read by opaque or unanalyzable code in scope ({}), so it cannot be proven unused.",
                scan.opaque.join("; ")
            ),
            true,
        ))
    }
}
