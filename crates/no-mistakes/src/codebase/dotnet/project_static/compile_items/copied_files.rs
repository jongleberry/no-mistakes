use super::{attribute, scope, BTreeSet, Node, Path, PathBuf};
use crate::codebase::dotnet::{
    msbuild_paths::has_msbuild_expression, resolve_msbuild_path, DotnetProjectFacts,
};
use roxmltree::Document;

impl DotnetProjectFacts {
    pub(in crate::codebase::dotnet) fn read_copied_files(&mut self, source: &str) {
        if let Ok(project) = Document::parse(source) {
            self.copied_files = collect(&project, &self.project_dir);
        }
    }
}

pub(super) fn collect(project: &Document<'_>, directory: &Path) -> BTreeSet<PathBuf> {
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
        let paths = attribute(item, "Include").or_else(|| attribute(item, "Update"));
        for path in paths
            .into_iter()
            .flat_map(|paths| paths.split(';'))
            .map(str::trim)
        {
            if !path.is_empty() && !path.contains(['*', '?']) && !has_msbuild_expression(path) {
                files.insert(resolve_msbuild_path(directory, path));
            }
        }
    }
    files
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
