use super::{Options, RULE_ID};
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_core::codebase::dependencies::graph::NodeId;
use no_mistakes_core::codebase::dependencies::{EdgeKind, ModuleGlobMatcher, RelationshipArg};
use no_mistakes_core::codebase::rules::config_diagnostic::ConfigAnchor;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn config_matchers(
    anchor: &ConfigAnchor,
    opts: &Options,
) -> Result<(Option<ModuleGlobMatcher>, Option<GlobSet>), Vec<RuleFinding>> {
    if opts.roots.is_empty()
        || (opts.forbidden_modules.is_empty() && opts.forbidden_files.is_empty())
    {
        let key = if opts.roots.is_empty() {
            "roots"
        } else if opts.forbidden_modules.is_empty() {
            "forbiddenModules"
        } else {
            "forbiddenFiles"
        };
        return Err(vec![config_emit(
            anchor,
            anchor.option_line(key),
            format!(
                "{RULE_ID}: each rule entry requires at least one root and \
                 one forbiddenModules or forbiddenFiles entry"
            ),
        )]);
    }
    let modules = match ModuleGlobMatcher::new_with_node_builtin_aliases(&opts.forbidden_modules) {
        Ok(matcher) => matcher,
        Err(error) => {
            return Err(vec![config_emit(
                anchor,
                anchor.invalid_glob_line("forbiddenModules", &opts.forbidden_modules),
                format!("{RULE_ID}: invalid glob pattern in forbiddenModules: {error}"),
            )]);
        }
    };
    let files = match build_globset(&opts.forbidden_files) {
        Ok(matcher) => matcher,
        Err(error) => {
            return Err(vec![config_emit(
                anchor,
                anchor.invalid_glob_line("forbiddenFiles", &opts.forbidden_files),
                format!("{RULE_ID}: invalid glob pattern in forbiddenFiles: {error}"),
            )]);
        }
    };
    Ok((modules, files))
}

fn config_emit(anchor: &ConfigAnchor, line: usize, message: String) -> RuleFinding {
    anchor.emit(RULE_ID, line, message, None, None)
}

pub(super) fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for p in patterns {
        builder.add(Glob::new(p)?);
    }
    Ok(Some(builder.build()?))
}

pub(super) fn edge_kind_str(k: &EdgeKind) -> String {
    k.as_str().to_string()
}

pub(super) fn effective_allowed_edges(
    opts: &Options,
) -> Option<std::collections::HashSet<EdgeKind>> {
    let mut set =
        no_mistakes_core::codebase::dependencies::relationship_filter(&opts.relationships)?;
    if !opts.include_type_imports {
        set.remove(&EdgeKind::TypeImport);
        set.remove(&EdgeKind::WorkspaceTypeImport);
    }
    Some(set)
}

pub(super) fn repro_command(
    root_str: &str,
    target_name: &str,
    node: &NodeId,
    relationships: &[RelationshipArg],
) -> String {
    let target_flag = match node {
        NodeId::Module(_) => format!("--target-module '{}'", target_name.replace('\'', "'\\''")),
        _ => format!("--filter '{}'", target_name.replace('\'', "'\\''")),
    };
    let rel_flags = if relationships.is_empty() {
        " --relationship all".to_string()
    } else {
        relationships
            .iter()
            .map(|r| format!(" --relationship {}", r.as_str()))
            .collect::<String>()
    };
    format!(
        "no-mistakes dependencies '{}' {target_flag}{rel_flags} --format json",
        root_str.replace('\'', "'\\''")
    )
}

/// Whether the rule follows Markdown links and reached a page that it could not
/// read. Such a page can use any allowed file.
pub(super) fn reaches_unread_markdown(
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
    sources: Option<&no_mistakes_core::codebase::ts_source::SourceStore>,
    reached_files: &no_mistakes_core::fx::PathSet,
) -> bool {
    allowed.is_none_or(|kinds| kinds.contains(&EdgeKind::MarkdownLink))
        && sources.is_some_and(|sources| {
            let pages = reached_files.iter().map(std::path::PathBuf::as_path);
            !no_mistakes_core::codebase::dependencies::graph::unread_markdown_pages(pages, sources)
                .is_empty()
        })
}

pub(super) fn component_gaps(
    root: &std::path::Path,
    graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
    reached: &no_mistakes_core::fx::PathSet,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Vec<RuleFinding> {
    use no_mistakes_core::codebase::ts_source::{is_component, relative_slash_path};
    if allowed.is_some_and(|edges| {
        !edges.iter().any(|kind| {
            matches!(
                kind,
                EdgeKind::Import
                    | EdgeKind::Require
                    | EdgeKind::DynamicImport
                    | EdgeKind::WorkspaceImport
                    | EdgeKind::TypeImport
                    | EdgeKind::WorkspaceTypeImport
                    | EdgeKind::Call
                    | EdgeKind::AssetImport
            )
        })
    }) {
        return Vec::new();
    }
    graph
        .component_script_gaps(allowed.is_none_or(|edges| edges.contains(&EdgeKind::Import)))
        .into_iter()
        .filter(|(path, _, _)| is_component(path) && reached.contains(*path))
        .map(|(path, _, reason)| RuleFinding {
            rule: RULE_ID.into(),
            file: relative_slash_path(root, path),
            line: 1,
            message: format!("cannot check dependencies in component script: {reason}"),
            target: Some("unanalyzable".into()),
            import: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        })
        .collect()
}

pub(super) fn angular_manifest_gaps(
    root: &std::path::Path,
    graph: &no_mistakes_core::codebase::dependencies::graph::DepGraph,
    reached: &no_mistakes_core::fx::PathSet,
    allowed: Option<&std::collections::HashSet<EdgeKind>>,
) -> Vec<RuleFinding> {
    use no_mistakes_core::codebase::angular_workspace::UnreadableKind;
    use no_mistakes_core::codebase::ts_source::relative_slash_path;
    if allowed.is_some_and(|edges| !edges.contains(&EdgeKind::AngularFileReplacement)) {
        return Vec::new();
    }
    graph.angular().workspace().unreadable.iter().filter(|manifest| {
        manifest.manifest.parent().is_some_and(|dir| reached.iter().any(|file| file.starts_with(dir)))
    }).map(|manifest| {
        let what = match manifest.kind { UnreadableKind::Read => "read", UnreadableKind::Parse => "parsed" };
        RuleFinding {
            rule: RULE_ID.into(),
            file: relative_slash_path(root, &manifest.manifest),
            line: 1,
            message: format!("cannot check Angular fileReplacements because manifest could not be {what}: {}", manifest.message),
            target: Some("unanalyzable".into()),
            import: None,
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        }
    }).collect()
}
