use super::options::{AliasEntry, AliasFind};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::test_config::shared_project_arrays::Context as Ctx;
use crate::integration_tests::types::{AliasResourceSite, ModuleNameMapping};
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::path::Path;

/// Bind literal and regex file aliases to the existing project-scoped import traversal.
/// Vite matches a whole path segment for string keys, with the first match winning.
pub(super) fn for_entries(entries: &[AliasEntry], root: &Path) -> Vec<ModuleNameMapping> {
    entries
        .iter()
        .map(|entry| {
            let target = entry.target.as_str();
            // A package match stops lookup without creating a local file edge.
            let file = Path::new(target).is_absolute()
                || target.starts_with("./")
                || target.starts_with("../");
            let raw_path = file.then(|| {
                slash_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                    root, target,
                ))
            });
            entry_mapping(&entry.find, raw_path, entry.resource_site.clone())
        })
        .collect()
}

pub(super) fn entry_mapping(
    find: &AliasFind,
    raw_path: Option<String>,
    resource_site: Option<AliasResourceSite>,
) -> ModuleNameMapping {
    use no_mistakes_testing_engine::vitest_project_merge::AliasReplacement;
    // Installed dependencies are outside the walk. A package alias can
    // have consumers there even when a story imports it directly.
    let local = match find {
        AliasFind::Prefix(key) => key.starts_with("@/") || key.starts_with(['.', '/']),
        AliasFind::Regex(pattern) => {
            !pattern.contains('|') && (pattern.starts_with(r"^@\/") || pattern.starts_with("^@/"))
        }
    };
    let alias = raw_path.as_ref().map(|path| AliasReplacement {
        target: normalize_path(Path::new(path)),
        site: resource_site,
        package_like: !local,
    });
    match find {
        AliasFind::Prefix(key) => ModuleNameMapping {
            pattern: if key.ends_with('/') {
                format!("^{}(.*)$", regex::escape(key))
            } else {
                format!("^{}(/.*)?$", regex::escape(key))
            },
            replacements: raw_path
                .map(|path| {
                    if key.ends_with('/') {
                        format!("{}/$1", path.trim_end_matches('/').replace('$', "$$"))
                    } else {
                        format!("{}$1", path.replace('$', "$$"))
                    }
                })
                .into_iter()
                .collect(),
            require_from: None,
            alias,
        },
        AliasFind::Regex(pattern) if !ends_with_unescaped_dollar(pattern) => {
            let groups = count_capturing_groups(pattern);
            let suffix = groups + 1;
            let replacements = raw_path
                .map(|path| {
                    if groups == 0 {
                        format!("{}$1", path.replace('$', "$$"))
                    } else {
                        format!("{path}${suffix}")
                    }
                })
                .into_iter()
                .collect();
            ModuleNameMapping {
                pattern: format!("(?:{pattern})(.*)$"),
                replacements,
                require_from: None,
                alias,
            }
        }
        AliasFind::Regex(pattern) => ModuleNameMapping {
            pattern: pattern.clone(),
            replacements: raw_path.into_iter().collect(),
            require_from: None,
            alias,
        },
    }
}

pub(super) fn parse_find_literal(expr: &Expression<'_>) -> Option<AliasFind> {
    match expr {
        Expression::StringLiteral(key) => {
            Some(AliasFind::Prefix(crate::ast::js_literal(key).into_owned()))
        }
        Expression::RegExpLiteral(rx) if rx.regex.flags.is_empty() => {
            let pattern = rx.regex.pattern.text.as_str();
            regress::Regex::new(pattern).ok()?;
            Some(AliasFind::Regex(pattern.to_owned()))
        }
        _ => None,
    }
}

fn ends_with_unescaped_dollar(pattern: &str) -> bool {
    if !pattern.ends_with('$') {
        return false;
    }
    let backslashes = pattern[..pattern.len() - 1]
        .bytes()
        .rev()
        .take_while(|&b| b == b'\\')
        .count();
    backslashes % 2 == 0
}

fn count_capturing_groups(pattern: &str) -> usize {
    let mut chars = pattern.chars().peekable();
    let mut escaped = false;
    let mut in_class = false;
    let mut groups = 0;
    while let Some(ch) = chars.next() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '[' if !in_class => in_class = true,
            ']' if in_class => in_class = false,
            '(' if !in_class => {
                if chars.peek() != Some(&'?') {
                    groups += 1;
                } else {
                    let mut look = chars.clone();
                    look.next();
                    if look.next() == Some('<') && !matches!(look.next(), Some('=' | '!')) {
                        groups += 1;
                    }
                }
            }
            _ => {}
        }
    }
    groups
}

/// Record the exact `new URL(..., import.meta.url)` call site that produced a
/// read alias target so setup traversal can withdraw only that resource edge.
pub(super) fn module_url_site(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Option<AliasResourceSite> {
    let url = match unwrap_ts_wrappers(value) {
        Expression::CallExpression(call) => {
            let Expression::NewExpression(new) =
                unwrap_ts_wrappers(call.arguments.first()?.as_expression()?)
            else {
                return None;
            };
            new
        }
        Expression::StaticMemberExpression(member) if member.property.name == "pathname" => {
            let Expression::NewExpression(new) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            new
        }
        _ => return None,
    };
    Some(AliasResourceSite {
        source: normalize_path(ctx.path),
        start: url.span().start,
    })
}

#[cfg(test)]
mod tests;
