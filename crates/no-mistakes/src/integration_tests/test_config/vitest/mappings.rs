use super::options::{AliasEntry, AliasFind};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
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
    match find {
        AliasFind::Prefix(key) => ModuleNameMapping {
            pattern: format!("^{}(/.*)?$", regex::escape(key)),
            replacements: raw_path
                .map(|path| format!("{}$1", path.replace('$', "$$")))
                .into_iter()
                .collect(),
            require_from: None,
            resource_site,
        },
        AliasFind::Regex(pattern) if !pattern.ends_with('$') && !pattern.contains('(') => {
            ModuleNameMapping {
                pattern: format!("{pattern}(.*)$"),
                replacements: raw_path
                    .map(|path| format!("{}$1", path.replace('$', "$$")))
                    .into_iter()
                    .collect(),
                require_from: None,
                resource_site,
            }
        }
        AliasFind::Regex(pattern) => ModuleNameMapping {
            pattern: pattern.clone(),
            replacements: raw_path.into_iter().collect(),
            require_from: None,
            resource_site,
        },
    }
}

/// Record the exact `new URL(..., import.meta.url)` call site that produced a
/// read alias target so setup traversal can withdraw only that resource edge.
pub(super) fn module_url_site(
    value: &Expression<'_>,
    target: &Path,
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
        target: normalize_path(target),
        line: line_number(ctx.source, url.span().start),
    })
}
