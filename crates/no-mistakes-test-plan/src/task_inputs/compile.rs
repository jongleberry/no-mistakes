//! Turns authored task inputs into matchers. What cannot be read exactly only ever widens a
//! selection: an inclusion selects everything under its leading directories, and an exclusion
//! is ignored. Both warn.

use super::patterns::{FileSet, Matcher, TaskGlob, Tool};
use super::syntax::{nx_spellings, turbo_spelling};
use super::unanalyzable_warning;
use globset::GlobBuilder;
use no_mistakes_core::tests::Warning;

/// `turbo_default` is the package directory of a Turbo list holding `$TURBO_DEFAULT$`.
pub(super) fn compile_file_set(
    tool: Tool,
    globs: &[TaskGlob],
    turbo_default: Option<&str>,
    source_file: &str,
    warnings: &mut Vec<Warning>,
) -> FileSet {
    let mut set = FileSet {
        package: turbo_default.unwrap_or_default().to_string(),
        ..FileSet::default()
    };
    for glob in globs {
        // Next to `$TURBO_DEFAULT$` Turbo applies an exclusion as written to package files.
        let as_written = glob.negated && turbo_default.is_some();
        let matchers = match tool {
            Tool::Nx => nx_matchers(glob),
            Tool::Turbo => turbo_matchers(glob, as_written),
        };
        match matchers {
            Ok(matchers) if glob.negated => {
                set.excludes.extend(matchers);
                // `$TURBO_ROOT$` also reaches files Turbo walks outside the package, where
                // an exclusion covers directory contents.
                if as_written && glob.base.is_empty() && !set.package.is_empty() {
                    set.outside_excludes
                        .extend(turbo_matchers(glob, false).unwrap_or_default());
                }
            }
            Ok(matchers) => set.includes.extend(matchers),
            Err(reason) if glob.negated => {
                warnings.push(warning(
                    glob,
                    source_file,
                    &reason,
                    "ignoring the exclusion",
                ));
            }
            // A wildcard-free path Turbo's parser rejects, such as `(marketing)`, is still
            // hashed as that file next to `$TURBO_DEFAULT$`.
            Err(reason) if tool == Tool::Turbo && glob.literal && is_path_like(&glob.pattern) => {
                set.includes
                    .push(Matcher::Under(join(&glob.base, &glob.pattern)));
                if turbo_default.is_none() {
                    warnings.push(warning(glob, source_file, &reason, "reading it as a path"));
                }
            }
            Err(reason) => {
                let dir = join(&glob.base, &readable_prefix(&glob.pattern));
                let dir = if dir == "**" { String::new() } else { dir };
                let consequence = if dir.is_empty() {
                    "selecting every file".to_string()
                } else {
                    format!("selecting everything under `{dir}`")
                };
                warnings.push(warning(glob, source_file, &reason, &consequence));
                set.includes.push(Matcher::Under(dir));
            }
        }
    }
    set
}

fn warning(glob: &TaskGlob, file: &str, reason: &str, consequence: &str) -> Warning {
    unanalyzable_warning(
        file,
        format!(
            "cannot evaluate task input glob `{}`: {reason}; {consequence}",
            glob.pattern
        ),
    )
}

fn nx_matchers(glob: &TaskGlob) -> Result<Vec<Matcher>, String> {
    let base = globset::escape(&glob.base);
    nx_spellings(&glob.pattern, glob.negated)?
        .iter()
        .flat_map(|spelling| covered(Tool::Nx, glob, &join(&base, spelling)))
        .map(|expression| {
            GlobBuilder::new(&expression)
                .literal_separator(true)
                .backslash_escape(true)
                .empty_alternates(true)
                .build()
                .map(|built| Matcher::Nx(built.compile_matcher()))
                .map_err(|err| err.to_string())
        })
        .collect()
}

fn turbo_matchers(glob: &TaskGlob, as_written: bool) -> Result<Vec<Matcher>, String> {
    let pattern = if as_written {
        glob.pattern.clone()
    } else {
        turbo_spelling(&glob.pattern)
    };
    // Turbo escapes `:` before it parses.
    let full = join(&wax::escape(&glob.base), &pattern.replace(':', "\\:"));
    let expressions = if as_written {
        vec![full]
    } else {
        covered(Tool::Turbo, glob, &full)
    };
    expressions
        .iter()
        .map(|expression| {
            wax::Glob::new(expression)
                .map(|built| Matcher::Turbo(Box::new(built.into_owned())))
                .map_err(|_| "Turbo's glob parser (`wax`) rejects it".to_string())
        })
        .collect()
}

/// The expressions one spelling stands for: a literal path or a `dir/` also names what is under it.
fn covered(tool: Tool, glob: &TaskGlob, full: &str) -> Vec<String> {
    let slash = glob.pattern.ends_with('/');
    // Turbo also excludes everything under whatever an exclusion matches.
    let expands = slash || glob.literal || (tool == Tool::Turbo && glob.negated);
    if !expands || full == "**" || full.ends_with("/**") {
        return vec![full.to_string()];
    }
    let under = format!("{full}/**");
    // `dir/` excludes the contents only; as an inclusion it may also name `dir` itself.
    if slash && glob.negated {
        vec![under]
    } else {
        vec![full.to_string(), under]
    }
}

/// Whether rejected text still reads as a file name, not as `!(...)`, `@(...)`, `+(...)` or a
/// repetition someone meant as a pattern.
fn is_path_like(pattern: &str) -> bool {
    !["!(", "@(", "+(", "<"]
        .iter()
        .any(|syntax| pattern.contains(syntax))
}

/// The leading segments without any wildcard or special syntax.
fn readable_prefix(pattern: &str) -> String {
    pattern
        .split('/')
        .take_while(|segment| {
            !segment.contains(['*', '?', '[', ']', '{', '}', '(', '<', '$', '\\'])
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Joins a directory and a pattern, resolving `.` and `..` as Turbo's path cleaning does. Nx
/// matches them as text, so its filesets handle them before this.
fn join(base: &str, pattern: &str) -> String {
    let joined = if base.is_empty() {
        pattern.to_string()
    } else {
        format!("{base}/{pattern}")
    };
    let normalized =
        no_mistakes_invocation::RepoPath::normalize_posix_relative(joined.trim_end_matches('/'));
    if normalized == "." {
        "**".to_string()
    } else {
        normalized
    }
}
