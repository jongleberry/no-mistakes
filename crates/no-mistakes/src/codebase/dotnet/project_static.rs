use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod compile_items;
pub(super) use compile_items::build_inputs::BuildInputs;
mod compile_patterns;
mod friends;
mod regexes;
mod usings;

use regexes::{conditional_property_group_regex, xml_comment_regex, xml_tag, xml_tag_last};

use super::project_items::default_compile_files;
use super::{resolve_msbuild_path, DotnetProjectFacts};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(in crate::codebase::dotnet) fn parse_project_static(
    project_path: &Path,
    source: &str,
    all_files: &[PathBuf],
) -> DotnetProjectFacts {
    let inventory_set = all_files.iter().map(PathBuf::as_path).collect();
    parse_with_sources(project_path, source, all_files, &inventory_set, None)
}

/// Whether the project file itself sets a property to true, read as the static
/// analysis reads it.
pub(super) fn project_file_enables(source: &str, property: &str) -> bool {
    let source = strip_xml_comments(source);
    usings::tag_true(&strip_conditional_property_groups(&source), property)
}

pub(super) fn parse_with_sources(
    project_path: &Path,
    source: &str,
    all_files: &[PathBuf],
    inventory_set: &crate::fx::FxHashSet<&Path>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
) -> DotnetProjectFacts {
    let xml = source;
    let source = strip_xml_comments(source);
    let source = strip_conditional_property_groups(&source);
    let source = source.as_ref();
    let project_dir = project_path.parent().unwrap_or_else(|| Path::new("."));
    let assembly_name = xml_tag(source, "AssemblyName").unwrap_or_else(|| {
        project_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Project")
            .to_string()
    });
    let mut metadata = compile_items::Metadata::default();
    let compile_files = static_compile_files(
        project_path,
        project_dir,
        xml,
        source,
        compile_items::Inventory {
            files: all_files,
            set: inventory_set,
        },
        sources,
        &mut metadata,
    );
    DotnetProjectFacts {
        project_path: project_path.to_path_buf(),
        project_dir: project_dir.to_path_buf(),
        assembly_name: assembly_name.clone(),
        root_namespace: xml_tag(source, "RootNamespace").unwrap_or(assembly_name),
        is_test: usings::is_test_project(source, &metadata.package_references),
        item_links: metadata.item_links,
        copied_files: metadata.copied_files,
        build_inputs: metadata.build_inputs.files(project_dir, all_files),
        build_patterns: metadata.build_inputs,
        copy_patterns: metadata.copy_patterns,
        compile_files,
        speculative_files: metadata.speculative,
        widened_compile_files: metadata.widened,
        uncertain_removed_files: metadata.uncertain_removed,
        xml_error: metadata.error,
        import_xml_errors: metadata.import_errors,
        unresolved_compile_includes: metadata.unresolved_includes,
        unresolved_package_references: metadata.unresolved_package_references,
        unresolved_project_references: metadata.unresolved_project_references,
        skipped_imports: metadata.skipped_imports,
        project_references: metadata.project_references,
        package_references: metadata.package_references,
        usings: usings::static_usings(xml, source),
        internals_visible_to: friends::static_friends(xml),
        import_directory_build_props: usings::directory_build_import_enabled(
            source,
            "ImportDirectoryBuildProps",
        ),
        import_directory_build_targets: usings::directory_build_import_enabled(
            source,
            "ImportDirectoryBuildTargets",
        ),
        directory_build_props_path: metadata.directory_build_props_path,
        directory_build_targets_path: metadata.directory_build_targets_path,
        ..Default::default()
    }
}

fn static_compile_files(
    project_path: &Path,
    project_dir: &Path,
    xml: &str,
    source: &str,
    inventory: compile_items::Inventory<'_>,
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    metadata: &mut compile_items::Metadata,
) -> BTreeSet<PathBuf> {
    let mut files = if default_compile_items_enabled(source) {
        let mut defaults = default_compile_files(inventory.files, project_dir);
        if inventory.files.len() > inventory.set.len() {
            defaults.retain(|path| inventory.set.contains(path.as_path()));
        }
        defaults
    } else {
        BTreeSet::new()
    };
    compile_items::apply(
        xml,
        project_path,
        project_dir,
        inventory,
        sources,
        &mut files,
        metadata,
    );
    files
}

fn default_compile_items_enabled(source: &str) -> bool {
    if !usings::is_sdk_project(source) {
        return false;
    }
    ["EnableDefaultItems", "EnableDefaultCompileItems"]
        .into_iter()
        .all(|tag| {
            xml_tag_last(source, tag).is_none_or(|value| !value.eq_ignore_ascii_case("false"))
        })
}

fn strip_xml_comments(source: &str) -> Cow<'_, str> {
    xml_comment_regex().replace_all(source, "")
}

fn strip_conditional_property_groups(source: &str) -> Cow<'_, str> {
    conditional_property_group_regex().replace_all(source, "")
}

impl super::DotnetFactMap {
    /// Path-based discovery has no configured projects. Keep its test universe
    /// intact and supply only the project facts needed to trace changed inputs.
    pub(crate) fn discover_copy_owners(
        &mut self,
        files: &[PathBuf],
        changed: &[PathBuf],
        sources: &crate::codebase::ts_source::SourceStore,
        is_test: impl Fn(&Path) -> bool,
    ) {
        let items = super::linked_items::candidates(files, Some(sources));
        let inventory = files.iter().map(PathBuf::as_path).collect();
        for path in files
            .iter()
            .filter(|path| path.extension().is_some_and(|ext| ext == "csproj"))
        {
            let source = match crate::codebase::ts_source::SourceStore::read_any_encoding(
                Some(sources),
                path,
            ) {
                Ok(source) => source,
                Err(error) => {
                    sources.record_msbuild_error(
                        path,
                        format!("Cannot read project copy items: {error}"),
                    );
                    self.failed_projects.insert(path.clone());
                    continue;
                }
            };
            let mut project = parse_with_sources(path, &source, &items, &inventory, Some(sources));
            super::linked_items::project(&mut project, &inventory, Some(sources));
            project.match_changed_copies(changed, sources);
            if changed.iter().any(|file| {
                project.build_inputs.contains(file)
                    || project.copied_files.contains(file)
                    || project.item_links.contains(file)
            }) && project.compile_files.iter().any(|file| is_test(file))
            {
                self.discovered_copy_owners.push(project);
            }
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod review_tests;
