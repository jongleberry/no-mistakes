//! Commands that start the command named after their own options.

mod folder;

/// How one launcher reads its options.
pub(crate) struct Launcher {
    /// Options that take no value.
    flags: &'static [&'static str],
    /// Options that take the next word, or an attached value.
    values: &'static [&'static str],
    /// Those of `values` that name the folder the command starts in.
    folders: &'static [&'static str],
    pub(crate) assignments: bool,
}

pub(crate) fn launcher(name: &str) -> Option<Launcher> {
    let (flags, values, assignments): (&[&str], &[&str], bool) = match name {
        "command" => (&["-p", "-v", "-V"], &[], false),
        "builtin" | "nohup" => (&[], &[], false),
        "exec" => (&["-c", "-l"], &["-a"], false),
        "env" => (
            &[
                "-",
                "-i",
                "-0",
                "-v",
                "--ignore-environment",
                "--null",
                "--debug",
            ],
            &["-u", "-C", "-a", "--unset", "--chdir", "--argv0"],
            true,
        ),
        "sudo" => (
            &[
                "-A",
                "-b",
                "-E",
                "-H",
                "-i",
                "-k",
                "-n",
                "-P",
                "-s",
                "-S",
                "-v",
                "-l",
                "-V",
                "--preserve-env",
                "--non-interactive",
                "--login",
                "--shell",
                "--set-home",
            ],
            &[
                "-C",
                "-D",
                "-g",
                "-h",
                "-p",
                "-R",
                "-r",
                "-T",
                "-t",
                "-U",
                "-u",
                "--chdir",
                "--chroot",
                "--close-from",
                "--command-timeout",
                "--group",
                "--host",
                "--other-user",
                "--prompt",
                "--role",
                "--type",
                "--user",
            ],
            true,
        ),
        "time" => (
            &["-p", "-a", "-v", "--verbose", "--portability", "--append"],
            &["-f", "-o", "--format", "--output"],
            false,
        ),
        "xargs" => (
            &[
                "-0",
                "-o",
                "-p",
                "-r",
                "-t",
                "-x",
                "--null",
                "--verbose",
                "--no-run-if-empty",
            ],
            &[
                "-a",
                "-d",
                "-E",
                "-I",
                "-L",
                "-n",
                "-P",
                "-s",
                "--arg-file",
                "--delimiter",
                "--max-args",
                "--max-chars",
                "--max-lines",
                "--max-procs",
            ],
            false,
        ),
        _ => return None,
    };
    let folders: &[&str] = match name {
        "env" => &["-C", "--chdir"],
        // `sudo -C` closes file descriptors.
        "sudo" => &["-D", "--chdir"],
        _ => &[],
    };
    Some(Launcher {
        flags,
        values,
        folders,
        assignments,
    })
}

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

pub(crate) enum Step {
    /// An option of the launcher that is this many words long.
    Option(usize),
    /// The first word of the command it starts.
    Command,
    Unknown,
}

impl Launcher {
    pub(crate) fn step(&self, word: &str) -> Step {
        if word == "--" || self.flags.contains(&word) {
            return Step::Option(1);
        }
        if !word.starts_with('-') {
            return Step::Command;
        }
        if let Some((long, _)) = word.split_once('=') {
            if self.values.contains(&long) || self.flags.contains(&long) {
                return Step::Option(1);
            }
        }
        if self.values.contains(&word) {
            return Step::Option(2);
        }
        // `-n1`, and clusters such as `-0r`.
        let Some(cluster) = word.strip_prefix('-').filter(|rest| !rest.starts_with('-')) else {
            return Step::Unknown;
        };
        for (index, letter) in cluster.char_indices() {
            let short = format!("-{letter}");
            if self.values.contains(&short.as_str()) {
                let attached = index + letter.len_utf8() < cluster.len();
                return Step::Option(if attached { 1 } else { 2 });
            }
            if !self.flags.contains(&short.as_str()) {
                return Step::Unknown;
            }
        }
        Step::Option(1)
    }
}
