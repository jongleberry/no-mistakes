use super::parsed;
use super::{
    has_shell_shebang, is_managed_runner_only, relative_slash_path, GlobSet, Path, Regex,
    RuleFinding, RULE_ID,
};

pub(super) fn check_source(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    cond_set: &GlobSet,
    patterns: &[Regex; 3],
    content: &str,
) -> Vec<RuleFinding> {
    let rel_str = relative_slash_path(root, path);
    if exclude_set.is_match(rel_str.as_str()) {
        return Vec::new();
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !matches!(ext, "sh" | "bash" | "zsh" | "fish" | "yml" | "yaml")
        && !has_shell_shebang(content)
    {
        return Vec::new();
    }

    if cond_set.is_match(rel_str.as_str()) && is_managed_runner_only(content) {
        return Vec::new();
    }

    let file = relative_slash_path(root, path);
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let parsed = parsed::parse(content, matches!(ext, "yml" | "yaml"), patterns);
    let mut offsets = parsed.offsets;
    offsets.extend(
        text_matches(patterns, content)
            .filter(|at| !parsed.spans.iter().any(|span| span.contains(at))),
    );

    offsets
        .into_iter()
        .map(|at| {
            let before = &content.as_bytes()[..at];
            let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: file.clone(),
                line,
                message: format!(
                    "{file}:{line}: git config user.name/email is banned \
                    \u{2014} use GIT_AUTHOR_*/GIT_COMMITTER_* env vars instead"
                ),
                import: None,
                target: None,
            }
        })
        .collect()
}

/// Matches in text that no grammar reads, such as YAML outside `run`, a `pwsh`
/// step or a script with a syntax error. Returns the offset of each `git`.
pub(super) fn text_matches<'a>(
    patterns: &'a [Regex],
    content: &'a str,
) -> impl Iterator<Item = usize> + 'a {
    patterns.iter().flat_map(move |pattern_re| {
        pattern_re
            .captures_iter(content)
            .filter_map(move |captures| {
                let mat = captures.get(0).expect("complete match");
                // A global option argument named --get is not a config query flag.
                let config_arguments = captures
                    .name("config")
                    .map_or(mat.as_str(), |config| &content[config.end()..mat.end()]);
                if is_read_only_config_match(config_arguments) {
                    return None;
                }
                if mat
                    .as_str()
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_ascii_digit())
                    && content[mat.end()..].starts_with('>')
                {
                    return None;
                }
                // When the match starts at '\n', the actual keyword is on the following
                // line; adjust line_start accordingly before checking for comments.
                let starts_at_newline = content.as_bytes().get(mat.start()) == Some(&b'\n');
                let line_start = if starts_at_newline {
                    mat.start() + 1
                } else {
                    content[..mat.start()].rfind('\n').map_or(0, |i| i + 1)
                };
                let line_text = content[line_start..]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim_start();
                if line_text.starts_with('#')
                    || line_text.starts_with("echo ")
                    || line_text.starts_with("printf ")
                {
                    return None;
                }
                Some(mat.start() + mat.as_str().find("git").unwrap_or(0))
            })
    })
}

pub(super) fn is_read_only_config_match(matched: &str) -> bool {
    matched
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '[' | ']'))
        .any(|token| {
            let token = token.trim_matches(|c| matches!(c, '\'' | '"' | '`'));
            matches!(
                token,
                "--get" | "--get-all" | "--get-regexp" | "--get-urlmatch"
            )
        })
}
