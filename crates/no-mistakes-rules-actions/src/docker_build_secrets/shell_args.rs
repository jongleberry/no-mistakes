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
    let mut i = 0;
    while i < rest.len() {
        let word = unquote(rest[i].0);
        if word.starts_with('-') {
            if matches!(
                word,
                "-H" | "--host" | "-c" | "--context" | "--config" | "-l" | "--log-level"
            ) {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        return match word {
            "build" => Some(("docker build", &rest[i + 1..])),
            "buildx" if rest.get(i + 1).is_some_and(|(w, _)| unquote(w) == "build") => {
                Some(("docker buildx build", &rest[i + 2..]))
            }
            "builder" if rest.get(i + 1).is_some_and(|(w, _)| unquote(w) == "build") => {
                Some(("docker builder build", &rest[i + 2..]))
            }
            _ => None,
        };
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
