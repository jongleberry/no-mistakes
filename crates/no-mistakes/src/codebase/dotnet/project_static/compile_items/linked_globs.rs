use super::{attribute, compile_patterns, scope, BTreeSet, Path, PathBuf, SourceStore};
use crate::codebase::dependencies::graph::LinkedPatterns;
use crate::codebase::dotnet::types::{CopyAction, CopyPattern};
use crate::codebase::dotnet::{msbuild_paths::has_msbuild_expression, resolve_msbuild_path};
use no_mistakes_invocation::{platform::path::is_windows_host, RepoPath};

/// A retarget can remove the last match. Track reachable directory prefixes
/// of explicit globs independently of the files currently under them.
fn record(
    project: &roxmltree::Document<'_>,
    directory: &Path,
    sources: Option<&SourceStore>,
    copies: &[CopyPattern],
    crossed: &mut BTreeSet<PathBuf>,
) {
    let Some(links) = sources
        .and_then(|s| s.plan_links.get())
        .filter(|l| !l.directory_links.is_empty())
    else {
        return;
    };
    let compile = project
        .descendants()
        .filter(|item| item.tag_name().name().eq_ignore_ascii_case("Compile"))
        .filter(|item| scope::classify_scope(*item) != scope::Scope::Disabled)
        .filter_map(|item| attribute(item, "Include"));
    let output_paths = copies
        .iter()
        .filter(|p| {
            matches!(
                p.action,
                CopyAction::Include { copies: true } | CopyAction::Update
            )
        })
        .map(|p| p.paths.as_str());
    let expressions: Vec<_> = compile
        .chain(output_paths)
        .flat_map(|list| list.split(';'))
        .map(str::trim)
        .filter(|part| part.contains(['*', '?']) && !has_msbuild_expression(part))
        .filter_map(|part| {
            let path = resolve_msbuild_path(directory, part);
            let pattern = RepoPath::slash_os_display(&path);
            compile_patterns::pattern_glob(&pattern, is_windows_host())
                .ok()
                .map(|glob| glob.regex().to_owned())
        })
        .collect();
    if let Ok(patterns) = LinkedPatterns::new(links, &links.root, true, &expressions) {
        for (_, prefix) in patterns.prefixes() {
            links.project_walk(prefix, false, |link| {
                crossed.insert(link.to_owned());
            });
        }
    }
}

impl super::Items<'_> {
    pub(super) fn read_items(&mut self, project: &roxmltree::Document<'_>) {
        let defaults = CopyPattern::resource_defaults(|key| {
            self.properties
                .get(&key.to_ascii_lowercase())
                .map(String::as_str)
        });
        (self.metadata.copied_files, self.metadata.copy_patterns) =
            super::copied_files::collect(project, self.directory, self.inventory, defaults);
        record(
            project,
            self.directory,
            self.sources,
            &self.metadata.copy_patterns,
            &mut self.metadata.item_links,
        );
    }
}

impl crate::codebase::dotnet::DotnetProjectFacts {
    pub(in crate::codebase::dotnet) fn read_copied_files(
        &mut self,
        source: &str,
        inventory: &[PathBuf],
        sources: Option<&super::SourceStore>,
    ) {
        if let Ok(project) = roxmltree::Document::parse(source) {
            (self.copied_files, self.copy_patterns) = super::copied_files::collect(
                &project,
                &self.project_dir,
                inventory,
                std::mem::take(&mut self.copy_patterns),
            );
            record(
                &project,
                &self.project_dir,
                sources,
                &self.copy_patterns,
                &mut self.item_links,
            );
        }
    }
}
