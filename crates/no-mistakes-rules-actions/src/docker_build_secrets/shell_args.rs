pub(super) fn skip_wrappers<'a>(mut words: &'a [(&'a str, usize)]) -> &'a [(&'a str, usize)] {
    loop {
        let Some(&(head, _)) = words.first() else {
            return words;
        };
        match unquote(head) {
            "env" => {
                words = &words[1..];
                while words.first().is_some_and(|(w, _)| {
                    w.starts_with('-') || (w.contains('=') && !w.starts_with('='))
                }) {
                    words = &words[1..];
                }
            }
            "sudo" | "command" | "time" | "noglob" => {
                words = &words[1..];
                while words.first().is_some_and(|(w, _)| w.starts_with('-')) {
                    words = &words[1..];
                }
            }
            _ => return words,
        }
    }
}

pub(super) fn docker_build_args<'a>(
    rest: &'a [(&'a str, usize)],
) -> Option<(&'static str, &'a [(&'a str, usize)])> {
    let idx = skip_flags_until(
        rest,
        &[
            "-H",
            "--host",
            "-c",
            "--context",
            "--config",
            "-l",
            "--log-level",
        ],
    )?;
    let word = unquote(rest[idx].0);
    if word == "build" {
        return Some(("docker build", &rest[idx + 1..]));
    }
    if word == "buildx" || word == "builder" {
        let sub_idx = skip_flags_until(&rest[idx + 1..], &["--builder", "-H", "--host"])?;
        if unquote(rest[idx + 1 + sub_idx].0) == "build" {
            let label = if word == "buildx" {
                "docker buildx build"
            } else {
                "docker builder build"
            };
            return Some((label, &rest[idx + 2 + sub_idx..]));
        }
    }
    None
}

fn skip_flags_until(words: &[(&str, usize)], value_flags: &[&str]) -> Option<usize> {
    let mut i = 0;
    while i < words.len() {
        let word = unquote(words[i].0);
        if !word.starts_with('-') {
            return Some(i);
        }
        i += if value_flags.contains(&word) { 2 } else { 1 };
    }
    None
}

pub(super) fn invoked_script_token<'a>(words: &'a [(&'a str, usize)]) -> Option<&'a str> {
    let &(cmd, _) = words.first()?;
    let cmd_clean = unquote(cmd);
    let base = cmd_clean.rsplit('/').next().unwrap_or(cmd_clean);
    if matches!(base, "bash" | "sh" | "zsh" | "dash" | "ash" | "ksh") {
        let candidate = words
            .iter()
            .skip(1)
            .map(|(w, _)| unquote(w))
            .find(|w| !w.starts_with('-'))?;
        return (!candidate.contains('$')).then_some(candidate);
    }
    (cmd_clean.starts_with("./") || cmd_clean.ends_with(".sh"))
        .then_some(cmd_clean)
        .filter(|path| !path.contains('$'))
}

pub(super) fn unquote(word: &str) -> &str {
    word.strip_prefix('"')
        .and_then(|w| w.strip_suffix('"'))
        .or_else(|| word.strip_prefix('\'').and_then(|w| w.strip_suffix('\'')))
        .unwrap_or(word)
}
