use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

pub(super) fn prefix_globs(root: &Path, base: &Path, patterns: &[String]) -> Vec<String> {
    crate::integration_tests::project_config::prefix_globs(root, base, &expand(patterns))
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
