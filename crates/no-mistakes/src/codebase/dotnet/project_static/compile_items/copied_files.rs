use super::{attribute, compile_patterns, scope, BTreeSet, Node, Path, PathBuf};
use crate::codebase::dotnet::{msbuild_paths::has_msbuild_expression, DotnetProjectFacts};
use roxmltree::Document;

impl DotnetProjectFacts {
    pub(in crate::codebase::dotnet) fn read_copied_files(
        &mut self,
        source: &str,
        inventory: &[PathBuf],
    ) {
        if let Ok(project) = Document::parse(source) {
            self.copied_files = collect(&project, &self.project_dir, inventory);
        }
    }
}

pub(super) fn collect(
    project: &Document<'_>,
    directory: &Path,
    inventory: &[PathBuf],
) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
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
        let paths = expand_paths(
            directory,
            include.or_else(|| attribute(item, "Update")),
            inventory,
        );
        let excluded = if include.is_some() {
            expand_paths(directory, attribute(item, "Exclude"), inventory)
        } else {
            BTreeSet::new()
        };
        files.extend(paths.difference(&excluded).cloned());
    }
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
