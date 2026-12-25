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
