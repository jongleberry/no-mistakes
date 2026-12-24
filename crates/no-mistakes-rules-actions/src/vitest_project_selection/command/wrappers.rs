//! The options of the wrappers that start the command after them.

/// The options of one wrapper that take a value.
struct Wrapper {
    short: &'static [char],
    long: &'static [&'static str],
}

fn wrapper(name: &str) -> Option<Wrapper> {
    let (short, long): (&[char], &[&str]) = match name {
        "command" | "nohup" => (&[], &[]),
        // `env -S` holds the command itself, so it is not listed.
        "env" => (&['u', 'C', 'a'], &["--unset", "--chdir", "--argv0"]),
        "nice" => (&['n'], &["--adjustment"]),
        "sudo" => (
            &['C', 'D', 'g', 'h', 'p', 'R', 'r', 't', 'T', 'U', 'u'],
            &[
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
        ),
        "time" => (&['f', 'o'], &["--format", "--output"]),
        _ => return None,
    };
    Some(Wrapper { short, long })
}

pub(super) fn is_wrapper(name: &str) -> bool {
    wrapper(name).is_some()
}

/// How many words the option `word` of the wrapper `name` takes.
pub(super) fn option_words(name: &str, word: &str) -> usize {
    let Some(wrapper) = wrapper(name) else {
        return 1;
    };
    if word.starts_with("--") {
        return if wrapper.long.contains(&word) { 2 } else { 1 };
    }
    // In a cluster such as `-Eu`, the first letter that takes a value ends it.
    // `-uci` carries the value, `-Eu ci` takes the next word.
    let cluster = &word[1..];
    match cluster.find(wrapper.short) {
        Some(at) if at + 1 == cluster.len() => 2,
        _ => 1,
    }
}
