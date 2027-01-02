use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

pub(super) fn prefix_globs(root: &Path, base: &Path, patterns: &[String]) -> Vec<String> {
    // Only the authored suffix may contain groups. A leading ! in the
    // directory would also turn a CI include into an exclusion.
    let directory = crate::codebase::ts_source::relative_slash_path(root, base);
    let prefix = if directory.is_empty() || directory == "." {
        String::new()
    } else {
        format!("{}/", escape_literal(&directory))
    };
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

pub(crate) fn escape_literal(directory: &str) -> String {
    let mut prefix = String::new();
    for ch in directory.chars() {
        if matches!(
            ch,
            '*' | '?' | '[' | ']' | '{' | '}' | '\\' | '(' | ')' | '!'
        ) {
            prefix.push('\\');
        }
        prefix.push(ch);
    }
    prefix
}

pub(super) fn expand<'a>(patterns: impl IntoIterator<Item = &'a String>) -> Vec<String> {
    // Vitest accepts dot-delimited alternatives and optional extension suffixes.
    // Translate only literal filename groups before escaping the project directory.
    static GROUP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\.\(([\w-]+(?:\|[\w-]+)+)\)").unwrap());
    static OPTIONAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\?\(([\w-]+)\)$").unwrap());

    static PREFIX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\.\?\(([\w-]+(?:\|[\w-]+)+)\)").unwrap());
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
        // A module prefix and a JSX suffix can both be optional in one extension.
        let mut push = |pattern: String| {
            if let Some(suffix) = OPTIONAL.captures(&pattern) {
                let stem = &pattern[..suffix.get(0).unwrap().start()];
                expanded.push(stem.to_owned());
                expanded.push(format!("{stem}{}", &suffix[1]));
            } else {
                expanded.push(pattern);
            }
        };
        if let Some(prefix) = PREFIX.captures(&pattern) {
            let group = prefix.get(0).unwrap();
            let stem = &pattern[..group.start()];
            let tail = &pattern[group.end()..];
            let choices = prefix[1].replace('|', ",");
            push(format!("{stem}.{tail}"));
            push(format!("{stem}.{{{choices}}}{tail}"));
        } else {
            push(pattern.into_owned());
        }
    }
    expanded
}

// Vitest checks the literal marker before collecting a matching source file.
// Use the request inventory and source store so helpers stay ordinary dependencies.
pub(super) fn include_source(
    lists: &[super::suites::SourceList],
    exclude: &[String],
    project: &Path,
    resolver: &dyn crate::codebase::ts_resolver::ImportResolution,
) -> Vec<String> {
    use crate::integration_tests::runner_config::record_vitest_source_gap;
    use crate::integration_tests::{project_config::build_globset, runner_config::cached_sources};
    use no_mistakes_ts_facts::glob_braces::has_extglob;
    let mut filters = Vec::new();
    let mut unresolved = None;
    for list in lists {
        if list.incomplete {
            unresolved = Some(list);
            record_vitest_source_gap(&list.source.module, list.line, false);
        }
        // Globset treats untranslated extglobs as literal text.
        for pattern in expand(&list.source.patterns) {
            if !has_extglob(&pattern) {
                if let Ok(filter) = build_globset(&[pattern]) {
                    filters.push((list, filter));
                    continue;
                }
            }
            unresolved = Some(list);
            record_vitest_source_gap(&list.source.module, list.line, false);
        }
    }
    if filters.is_empty() && unresolved.is_none() {
        return Vec::new();
    }
    let Some(files) = resolver.visible_files() else {
        return Vec::new();
    };
    let excluded = build_globset(&expand(exclude)).ok();
    let sources = cached_sources();
    let mut matches = Vec::new();
    files.visit_visible(&mut |path| {
        let Ok(rel) = path.strip_prefix(project) else {
            return;
        };
        let pattern_match = filters.iter().find(|(_, filter)| filter.is_match(rel));
        // Unknown patterns can hide an importer outside the graph. Only a
        // readable match can establish that the file itself is a test.
        let list = pattern_match.map(|(list, _)| *list).or(unresolved);
        let Some(list) = list else {
            return;
        };
        let indexed = crate::codebase::dependencies::extract::is_indexable(path);
        if pattern_match.is_none() && indexed {
            return;
        }
        if excluded.as_ref().is_some_and(|filter| filter.is_match(rel)) {
            return;
        }
        let has_marker = if indexed {
            crate::codebase::ts_source::SourceStore::read_for_discovery(sources.as_deref(), path)
                .is_ok_and(|s| s.contains("import.meta.vitest"))
        } else {
            crate::codebase::ts_source::SourceStore::contains_for_discovery(
                sources.as_deref(),
                path,
                b"import.meta.vitest",
            )
            .unwrap_or(false)
        };
        if has_marker {
            if !indexed {
                record_vitest_source_gap(&list.source.module, list.line, true);
            }
            if pattern_match.is_none() {
                return;
            }
            matches.push(globset::escape(
                &crate::codebase::ts_source::relative_slash_path(project, path),
            ));
        }
    });
    matches.sort();
    matches
}

pub(crate) fn is_vitest_project_array_path(path: &Path) -> bool {
    const EXTENSIONS: &[&str] = &["mts", "ts", "mjs", "js", "cjs", "cts", "json"];
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return false;
    };
    EXTENSIONS.contains(&extension)
        && path.file_stem().is_some_and(|stem| {
            matches!(stem.to_str(), Some("vitest.workspace" | "vitest.projects"))
        })
}
