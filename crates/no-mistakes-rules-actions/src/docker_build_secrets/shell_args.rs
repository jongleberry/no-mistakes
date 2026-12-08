use super::shell_invoke::DirState;

pub(super) fn skip_wrappers<'a>(
    mut words: &'a [(&'a str, usize)],
    mut dir: DirState,
) -> (&'a [(&'a str, usize)], DirState) {
    loop {
        let Some(&(head, _)) = words.first() else {
            return (words, dir);
        };
        words = match unquote(head) {
            "env" => consume_wrapper_args(
                &words[1..],
                &["-u", "--unset", "-S", "--split-string"],
                true,
                true,
                &mut dir,
            ),
            "sudo" => consume_wrapper_args(
                &words[1..],
                &[
                    "-u",
                    "--user",
                    "-g",
                    "--group",
                    "-C",
                    "--close-from",
                    "-h",
                    "--host",
                    "-p",
                    "--prompt",
                    "-r",
                    "--role",
                    "-t",
                    "--type",
                    "-T",
                    "--command-timeout",
                    "-U",
                    "--other-user",
                ],
                false,
                false,
                &mut dir,
            ),
            "command" | "time" | "noglob" => {
                consume_wrapper_args(&words[1..], &[], false, false, &mut dir)
            }
            _ => return (words, dir),
        };
    }
}

fn consume_wrapper_args<'a>(
    mut words: &'a [(&'a str, usize)],
    value_flags: &[&str],
    allow_assignments: bool,
    track_chdir: bool,
    dir: &mut DirState,
) -> &'a [(&'a str, usize)] {
    let mut after_double_dash = false;
    while let Some(&(raw, _)) = words.first() {
        let word = unquote(raw);
        if !after_double_dash && word == "--" {
            after_double_dash = true;
            words = &words[1..];
        } else if !after_double_dash && track_chdir && matches!(word, "-C" | "--chdir") {
            let target = words.get(1).map_or("", |(w, _)| unquote(w));
            *dir = dir.clone().step(target);
            words = &words[words.len().min(2)..];
        } else if !after_double_dash && track_chdir && word.starts_with("--chdir=") {
            *dir = dir.clone().step(unquote(&word["--chdir=".len()..]));
            words = &words[1..];
        } else if !after_double_dash && track_chdir && word.starts_with("-C") && word.len() > 2 {
            *dir = dir.clone().step(unquote(&word[2..]));
            words = &words[1..];
        } else if !after_double_dash && value_flags.contains(&word) {
            words = &words[words.len().min(2)..];
        } else if (!after_double_dash && word.starts_with('-'))
            || (allow_assignments && word.contains('=') && !word.starts_with('='))
        {
            words = &words[1..];
        } else {
            return words;
        }
    }
    words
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

pub(super) fn valid_build_arg_name(spec: &str) -> String {
    let raw_name = spec.split_once('=').map_or(spec, |(name, _)| name);
    let candidate = unquote_shell_key(raw_name);
    let trimmed = candidate.trim();
    if super::options::is_valid_env_name(trimmed) {
        trimmed.to_owned()
    } else {
        String::new()
    }
}

fn unquote_shell_key(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut quote = None;
    for ch in raw.chars() {
        if quote.is_none() && matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if quote == Some(ch) {
            quote = None;
        } else {
            out.push(ch);
        }
    }
    out
}

pub(super) fn unquote(word: &str) -> &str {
    word.strip_prefix('"')
        .and_then(|w| w.strip_suffix('"'))
        .or_else(|| word.strip_prefix('\'').and_then(|w| w.strip_suffix('\'')))
        .unwrap_or(word)
}
