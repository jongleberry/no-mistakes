use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

pub(super) fn prefix_globs(root: &Path, base: &Path, patterns: &[String]) -> Vec<String> {
    // Only the authored suffix may contain groups. A leading ! in the
    // directory would also turn a CI include into an exclusion.
    let directory = crate::codebase::ts_source::relative_slash_path(root, base);
    let mut prefix = String::new();
    if !directory.is_empty() && directory != "." {
        for ch in directory.chars() {
            if matches!(
                ch,
                '*' | '?' | '[' | ']' | '{' | '}' | '\\' | '(' | ')' | '!'
            ) {
                prefix.push('\\');
            }
            prefix.push(ch);
        }
        prefix.push('/');
    }
    expand(patterns)
        .into_iter()
        .map(|pattern| {
            format!(
                "{prefix}{}",
                no_mistakes_rule_kernel::paths::without_dot_slash(&pattern)
            )
        })
        .collect()
}

pub(super) fn expand<'a>(patterns: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    // Vitest accepts dot-delimited alternatives and optional extension suffixes.
    // Translate only literal filename groups before escaping the project directory.
    static GROUP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\.\(([\w-]+(?:\|[\w-]+)+)\)").unwrap());
    static OPTIONAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\?\(([\w-]+)\)$").unwrap());

    let mut expanded = Vec::new();
    for pattern in patterns {
        let pattern = GROUP.replace_all(pattern, |captures: &regex::Captures<'_>| {
            // Check the trailing dot without consuming it. It can start the next group.
            let group = captures.get(0).unwrap();
            if pattern[group.end()..].starts_with('.') {
                format!(".{{{}}}", captures[1].replace('|', ","))
            } else {
                group.as_str().to_owned()
            }
        });
        if let Some(suffix) = OPTIONAL.captures(&pattern) {
            let stem = &pattern[..suffix.get(0).unwrap().start()];
            expanded.push(stem.to_owned());
            expanded.push(format!("{stem}{}", &suffix[1]));
        } else {
            expanded.push(pattern.into_owned());
        }
    }
    expanded
}
