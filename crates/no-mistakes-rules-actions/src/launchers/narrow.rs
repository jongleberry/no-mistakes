//! Launchers that only one reader looks past.

use super::Launcher;

/// `nice`, which only Vitest project selection reads past.
pub(crate) fn nice(name: &str) -> Option<Launcher> {
    (name == "nice").then_some(Launcher {
        flags: &[],
        values: &["-n", "--adjustment"],
        folders: &[],
        assignments: false,
    })
}

/// GNU `timeout`, whose command follows its options and a duration. Only the
/// configured wrapper is read this way.
pub(crate) fn timeout(name: &str) -> Option<Launcher> {
    matches!(name, "timeout" | "gtimeout").then_some(Launcher {
        flags: &[
            "-f",
            "-p",
            "-v",
            "--foreground",
            "--preserve-status",
            "--verbose",
        ],
        values: &["-k", "-s", "--kill-after", "--signal"],
        folders: &[],
        assignments: false,
    })
}
