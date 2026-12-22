use crate::env_policy::unused::ScopeScan;
use crate::env_policy::UnusedPolicy;

const RUNTIME_READ: &[&str] = &[
    "BASH_ENV",
    "BASHOPTS",
    "CDPATH",
    "ENV",
    "GLOBIGNORE",
    "HISTCONTROL",
    "HISTFILE",
    "HISTIGNORE",
    "HISTSIZE",
    "HOME",
    "IFS",
    "LANG",
    "LC_ALL",
    "LC_COLLATE",
    "LC_CTYPE",
    "LC_MESSAGES",
    "LC_NUMERIC",
    "LC_TIME",
    "MAIL",
    "MAILCHECK",
    "MAILPATH",
    "OLDPWD",
    "PATH",
    "PROMPT_COMMAND",
    "PS1",
    "PS2",
    "PS3",
    "PS4",
    "PWD",
    "SHELL",
    "SHELLOPTS",
    "TMOUT",
    "TZ",
    "TMPDIR",
    "LANGUAGE",
];

const PROXY_READ: &[&str] = &[
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
];

fn runtime_read(name: &str) -> bool {
    RUNTIME_READ.contains(&name)
        || name.starts_with("NODE_")
        || name.starts_with("PYTHON")
        || PROXY_READ.contains(&name.to_ascii_uppercase().as_str())
}

pub(super) fn message(
    rel: &str,
    scope: &str,
    name: &str,
    unused: Option<&UnusedPolicy>,
    scan: Option<&ScopeScan>,
    shadowed: bool,
) -> Option<(String, bool)> {
    let (unused, scan) = unused.zip(scan)?;
    if runtime_read(name) {
        return None;
    }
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
                "{rel}: {scope} env `{name}` may be read by opaque or unanalyzable code in scope ({}), so it cannot be proven unused. A variable that any step, action input, or tracked script in scope reads is already counted, so `unused.allow` is not needed for it.",
                scan.opaque.join("; ")
            ),
            true,
        ))
    }
}
