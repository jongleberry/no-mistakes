/// A pin may start at the line start, after a JavaScript `\n`/`\r`/`\t` escape,
/// or after a character that cannot continue a path, name, or version.
macro_rules! left {
    () => {
        r"(?:^|\\[nrt]|[^A-Za-z0-9_.:/@\\-])"
    };
}

/// A pin ends at the line end or at a character that cannot continue a tag.
/// A single trailing `.` (sentence end) is allowed.
macro_rules! right {
    () => {
        r"(?:$|[^A-Za-z0-9_.:/@+-]|\.(?:$|[^0-9A-Za-z_-]))"
    };
}

/// Repository path component in Docker's grammar: alphanumeric runs joined by
/// `.`, `_`, `__`, or `-`+, as in `my.image`. Used only where the tag is
/// version-shaped or `v<N>`, after `image:`/`FROM`, or on a digest, so
/// `a.b.mts:12` is never read as an image.
macro_rules! comp_dot {
    () => {
        r"[a-z0-9]+(?:(?:\.|_{1,2}|-+)[a-z0-9]+)*"
    };
}

/// Dotless component for the context-free bare-integer tag; a dot would let
/// `internal/binder.go:1755` and `page.tsx:1:1` through.
macro_rules! comp {
    () => {
        r"[a-z0-9]+(?:(?:_{1,2}|-+)[a-z0-9]+)*"
    };
}

/// First component: starts with a letter, so `51088:6379` is never an image.
macro_rules! comp_l {
    () => {
        r"[a-z][a-z0-9]*(?:(?:_{1,2}|-+)[a-z0-9]+)*"
    };
}

/// One DNS label (RFC 1123): alphanumeric at both ends, hyphens only inside.
macro_rules! label {
    () => {
        "[a-z0-9](?:[a-z0-9-]*[a-z0-9])?"
    };
}

/// Registry host: a dotted name (with optional port) or `localhost:port`.
macro_rules! host {
    () => {
        concat!(
            "(?:(?:",
            label!(),
            r"\.)+",
            label!(),
            "(?::[0-9]{1,5})?|localhost:[0-9]{1,5})"
        )
    };
}

/// Version-shaped tags: dotted numeric, `N-variant`, or `pgN`. Digits are
/// ASCII, never `\d`, so Unicode digits are not versions.
macro_rules! tag {
    () => {
        concat!(
            r"(?:v?[0-9]+(?:\.[0-9]+)+",
            sfx!(),
            r"|[0-9]+-[A-Za-z][A-Za-z0-9_]*(?:[.-][A-Za-z0-9_]+)*",
            r"|pg[0-9]+(?:\.[0-9]+)*",
            sfx!(),
            ")"
        )
    };
}

macro_rules! sfx {
    () => {
        r"(?:[-+][A-Za-z0-9_]+(?:[.-][A-Za-z0-9_]+)*)?"
    };
}

/// An optional trailing digest is part of the pin only when it is complete.
macro_rules! digest_opt {
    () => {
        r"(?:@sha256:[0-9a-f]{64})?"
    };
}

/// End of a tagged image: a normal pin end, or the `@sha256:` of an
/// interpolated or short digest, so `app:1.2.3@sha256:${digest}` reports only
/// the concrete tag instead of being dropped or reported with a stub digest.
macro_rules! image_end {
    () => {
        concat!("(?:", right!(), "|@sha256:)")
    };
}

/// `image:` values, `FROM` lines: the only places a slashless `postgres:18`,
/// a bare-integer `valkey/valkey-bundle:9`, or a major-only `repo:v2` is
/// unambiguously an image (`users/list:v2` is an API key elsewhere). A path
/// under a registry host needs no context for either `:9` or `:v2`.
macro_rules! image_context {
    () => {
        r#"(?:\bimage\\?["']?:\s*(?:\\?["'])?|\bFROM\s+(?:--platform=\S+\s+)?["']?)"#
    };
}
