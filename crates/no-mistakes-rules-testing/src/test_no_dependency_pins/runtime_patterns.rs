//! Default line patterns for pins in container images, CI setup inputs,
//! Homebrew formulae, and runner labels.
//!
//! Every pattern captures the pin in a named `pin` group and carries its own
//! left and right boundary so prose, stack frames, paths, and `file.ts:12`
//! locations are not read as versions. The scanner resumes each search at the
//! end of the pin, which lets one separator character close a pin and open the
//! next.
//!
//! Docker references are ASCII-only. Digits are `[0-9]`, never `\d`, so a
//! non-ASCII character is never a digit (`ghcr.io/acme/api:v2β` reports
//! `ghcr.io/acme/api:v2`). Context keywords use Unicode `\b`, so `éimage` and
//! `brewé` are not `image` or `brew`.

/// `(reason, regex, line_context)`: the pattern only runs on lines matching
/// `line_context` when one is given.
pub(super) type RuntimePattern = (&'static str, &'static str, Option<&'static str>);

#[macro_use]
mod fragments;

pub(super) const RUNTIME_PATTERNS: &[RuntimePattern] = &[
    (
        "container image tag",
        concat!(
            left!(),
            r"(?P<pin>(?:",
            host!(),
            "/",
            comp!(),
            "(?:/",
            comp!(),
            r")*:[0-9]+|(?:",
            host!(),
            "/",
            comp_dot!(),
            "|",
            comp_l!(),
            "/",
            comp_dot!(),
            ")(?:/",
            comp_dot!(),
            ")*:",
            tag!(),
            "|",
            host!(),
            "/",
            comp_dot!(),
            "(?:/",
            comp_dot!(),
            r")*:v[0-9]+)",
            digest_opt!(),
            ")",
            image_end!()
        ),
        None,
    ),
    (
        "container image tag",
        concat!(
            image_context!(),
            "(?P<pin>(?:",
            comp_l!(),
            ":(?:",
            tag!(),
            r"|v?[0-9]+)|",
            comp_l!(),
            "(?:/",
            comp_dot!(),
            r")+:v?[0-9]+)",
            digest_opt!(),
            ")",
            image_end!()
        ),
        None,
    ),
    // `image:ghcr.io/acme/api:v2` with nothing between the key and the host: the
    // context-free pattern's left boundary rejects the `:`, so this tight form
    // keeps it. Any space or quote after the colon belongs to that pattern, so a
    // tag is never reported twice.
    (
        "container image tag",
        concat!(
            r#"\bimage\\?["']?:"#,
            "(?P<pin>",
            host!(),
            "/",
            comp_dot!(),
            "(?:/",
            comp_dot!(),
            r")*:v[0-9]+",
            digest_opt!(),
            ")",
            image_end!()
        ),
        None,
    ),
    (
        "container image digest",
        concat!(
            left!(),
            "(?P<pin>(?:",
            host!(),
            "/)?",
            comp_dot!(),
            "(?:/",
            comp_dot!(),
            ")*@sha256:[0-9a-f]{64})",
            right!()
        ),
        None,
    ),
    (
        "setup action version",
        concat!(
            r"(?:^|[^A-Za-z0-9_.-])(?P<pin>(?:node|python|go|java|ruby|dotnet|php|bun|deno)",
            r#"-version(?:\\?["'])?:\s*(?:"#,
            r#"\\?"[0-9][A-Za-z0-9._+-]*\\?"|\\?'[0-9][A-Za-z0-9._+-]*\\?'|[0-9][A-Za-z0-9._+-]*))"#
        ),
        None,
    ),
    (
        "versioned Homebrew formula",
        r"(?:^|[^A-Za-z0-9_.@-])(?P<pin>[a-z][a-z0-9+_-]*@[0-9]+(?:\.[0-9]+)?)(?:$|[^A-Za-z0-9_.@-]|\.(?:$|[^0-9A-Za-z_-]))",
        Some(r"(?i)\b(?:brew|homebrew|linuxbrew)\b|/Cellar/"),
    ),
    (
        "versioned runner label",
        concat!(
            left!(),
            r"(?P<pin>ubuntu-[0-9]{2}\.[0-9]{2}(?:-arm)?|macos-[0-9]{2}(?:-(?:intel|large|xlarge))?",
            r"|windows-(?:20[0-9]{2}|11-arm)(?:-vs[0-9]{4})?)",
            r"(?:$|[^A-Za-z0-9_.-]|\.(?:$|[^0-9A-Za-z_-]))"
        ),
        None,
    ),
];

pub(super) fn all() -> &'static [RuntimePattern] {
    RUNTIME_PATTERNS
}

#[cfg(test)]
mod tests;
