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
        self.finish_copies();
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
        inventory_set: &crate::fx::FxHashSet<&Path>,
        sources: Option<&super::SourceStore>,
    ) {
        // MSBuild supplies the effective properties, but its live item list
        // cannot tell us whether a deleted resource would have been removed.
        let mut metadata = super::Metadata::default();
        metadata.resources.copies_only = true;
        metadata.resources.evaluated = Some(std::mem::take(&mut self.copy_patterns));
        super::apply(
            source,
            &self.project_path,
            &self.project_dir,
            super::Inventory {
                files: inventory,
                set: inventory_set,
            },
            sources,
            &mut BTreeSet::new(),
            &mut metadata,
        );
        // A standalone SDK evaluation can omit solution-relative references.
        // Keep the uncertainty for planning without changing evaluated edges.
        self.incomplete_evaluated_references = metadata.error.is_some()
            || !metadata.import_errors.is_empty()
            || !metadata.skipped_imports.is_empty()
            || !metadata.unresolved_project_references.is_empty()
            || !metadata
                .project_references
                .is_subset(&self.project_references);
        self.build_patterns = metadata.build_inputs;
        self.copy_patterns = metadata.copy_patterns;
        self.copied_files = metadata.copied_files;
        self.item_links = metadata.item_links;
    }
}
