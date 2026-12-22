use super::Ctx;
use crate::env_policy::unused::{inheriting, mention, scan_scope, ScopeScan, TrackedFiles};
use crate::env_policy::UnusedPolicy;
use serde_yaml::{Mapping, Value};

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

/// The `unused` verdicts for one scope's `env` entries.
pub(super) struct Unused<'a> {
    rel: &'a str,
    scope: &'a str,
    owner: &'a Mapping,
    job: Option<&'a Mapping>,
    root: &'a Value,
    host: &'a dyn TrackedFiles,
    policy: &'a UnusedPolicy,
    /// Scan of the whole scope, shared by the names nothing overrides.
    whole: Option<ScopeScan>,
}

impl<'a> Unused<'a> {
    pub(super) fn new(
        ctx: &Ctx<'a>,
        owner: &'a Mapping,
        job: Option<&'a Mapping>,
        scope: &'a str,
    ) -> Option<Self> {
        Some(Self {
            rel: ctx.rel,
            scope,
            owner,
            job,
            root: ctx.root,
            host: ctx.tracked?,
            policy: ctx.policy.unused.as_ref()?,
            whole: None,
        })
    }

    /// The message for `name`, and whether it is unproven rather than unused.
    pub(super) fn judge(&mut self, name: &str) -> Option<(String, bool)> {
        if runtime_read(name) || self.policy.allow.contains(name) {
            return None;
        }
        let (rel, scope) = (self.rel, self.scope);
        let seen = inheriting(self.owner, name);
        let overridden;
        let scan = if seen == *self.owner {
            self.whole
                .get_or_insert_with(|| scan_scope(self.owner, self.root, self.host, self.job))
        } else {
            overridden = scan_scope(&seen, self.root, self.host, self.job);
            &overridden
        };
        if scan.readers.contains(name) {
            return None;
        }
        if !scan.opaque.is_empty() {
            return Some((
                format!(
                    "{rel}: {scope} env `{name}` may be read by opaque or unanalyzable code in scope ({}), so it cannot be proven unused. A variable that any step, action input, or tracked script in scope reads is already counted, so `unused.allow` is not needed for it.",
                    scan.opaque.join("; ")
                ),
                true,
            ));
        }
        if let Some(place) = mention(name, &seen, &scan.files) {
            return Some((
                format!(
                    "{rel}: {scope} env `{name}` has no recognized reader, but its name appears at {place}, so it cannot be proven unused. Remove `{name}` if that text does not read it, or add it to `unused.allow` if it does."
                ),
                true,
            ));
        }
        Some((
            format!(
                "{rel}: {scope} sets env `{name}`, but no step, action input, or tracked script in its scope reads it. Remove `{name}` or read it explicitly; add it to `unused.allow` only when a configured tool reads it outside visible code."
            ),
            false,
        ))
    }
}
