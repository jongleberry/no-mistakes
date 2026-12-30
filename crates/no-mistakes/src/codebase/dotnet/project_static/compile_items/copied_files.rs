use super::{attribute, compile_patterns, scope, BTreeSet, Node, Path, PathBuf};
use crate::codebase::dotnet::types::CopyPattern;
use crate::codebase::dotnet::{msbuild_paths::has_msbuild_expression, DotnetProjectFacts};
use roxmltree::Document;

impl DotnetProjectFacts {
    // A deleted path is absent from the inventory. Only copy declarations
    // should see these candidates, never Compile or test discovery.
    pub(crate) fn match_changed_copies(&mut self, changed: &[PathBuf]) {
        for pattern in &self.copy_patterns {
            self.copied_files.extend(matches_for_item(
                &self.project_dir,
                &pattern.paths,
                pattern.exclude.as_deref(),
                changed,
            ));
        }
    }

    pub(in crate::codebase::dotnet) fn read_copied_files(
        &mut self,
        source: &str,
        inventory: &[PathBuf],
    ) {
        if let Ok(project) = Document::parse(source) {
            (self.copied_files, self.copy_patterns) =
                collect(&project, &self.project_dir, inventory);
        }
    }
}

pub(super) fn collect(
    project: &Document<'_>,
    directory: &Path,
    inventory: &[PathBuf],
) -> (BTreeSet<PathBuf>, Vec<CopyPattern>) {
    let mut files = BTreeSet::new();
    let mut patterns = Vec::new();
    for item in project.descendants().filter(Node::is_element) {
        if !["None", "Content", "EmbeddedResource"]
            .iter()
            .any(|kind| item.tag_name().name().eq_ignore_ascii_case(kind))
            || !item
                .parent_element()
                .is_some_and(|parent| parent.tag_name().name().eq_ignore_ascii_case("ItemGroup"))
            || scope::classify_scope(item) == scope::Scope::Disabled
            || !copies_to_output(item)
        {
            continue;
        }
        let include = attribute(item, "Include");
        let Some(paths) = include.or_else(|| attribute(item, "Update")) else {
            continue;
        };
        let exclude = include.and_then(|_| attribute(item, "Exclude"));
        files.extend(matches_for_item(directory, paths, exclude, inventory));
        if paths.contains(['*', '?']) {
            patterns.push(CopyPattern {
                paths: paths.to_owned(),
                exclude: exclude.map(str::to_owned),
            });
        }
    }
    (files, patterns)
}

fn matches_for_item(
    directory: &Path,
    paths: &str,
    exclude: Option<&str>,
    inventory: &[PathBuf],
) -> BTreeSet<PathBuf> {
    let mut files = expand_paths(directory, Some(paths), inventory);
    let excluded = expand_paths(directory, exclude, inventory);
    files.retain(|file| !excluded.contains(file));
    files
}

fn expand_paths(directory: &Path, paths: Option<&str>, inventory: &[PathBuf]) -> BTreeSet<PathBuf> {
    paths
        .into_iter()
        .flat_map(|paths| paths.split(';'))
        .map(str::trim)
        .filter(|path| !path.is_empty() && !has_msbuild_expression(path))
        .flat_map(|path| compile_patterns::expand(directory, path, inventory))
        .collect()
}

fn copies_to_output(item: Node<'_, '_>) -> bool {
    let key = "CopyToOutputDirectory";
    attribute(item, key)
        .into_iter()
        .chain(
            item.children()
                .filter(|child| {
                    child.tag_name().name().eq_ignore_ascii_case(key)
                        && scope::classify_scope(*child) != scope::Scope::Disabled
                })
                .filter_map(|child| child.text()),
        )
        .any(|value| {
            ["Always", "PreserveNewest", "IfDifferent"]
                .iter()
                .any(|mode| value.trim().eq_ignore_ascii_case(mode))
        })
}
