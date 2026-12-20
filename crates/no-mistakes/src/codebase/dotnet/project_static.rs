use std::borrow::Cow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod compile_items;
mod compile_patterns;
mod regexes;
mod usings;

use regexes::{
    conditional_property_group_regex, static_item_regex, xml_comment_regex, xml_tag, xml_tag_last,
};

use super::project_items::default_compile_files;
use super::{resolve_msbuild_path, DotnetProjectFacts};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
pub(in crate::codebase::dotnet) fn parse_project_static(
    project_path: &Path,
    source: &str,
    all_files: &[PathBuf],
) -> DotnetProjectFacts {
    parse_with_sources(project_path, source, all_files, None)
}

pub(super) fn parse_with_sources(
    project_path: &Path,
    source: &str,
    all_files: &[PathBuf],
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
    let package_references = static_package_references(source);
    DotnetProjectFacts {
        project_path: project_path.to_path_buf(),
        project_dir: project_dir.to_path_buf(),
        assembly_name: assembly_name.clone(),
        root_namespace: xml_tag(source, "RootNamespace").unwrap_or(assembly_name),
        is_test: usings::is_test_project(source, &package_references),
        compile_files: static_compile_files(
            project_dir,
            xml,
            source,
            all_files,
            sources,
            &mut metadata,
        ),
        speculative_files: metadata.speculative,
        widened_compile_files: metadata.widened,
        uncertain_removed_files: metadata.uncertain_removed,
        xml_error: metadata.error,
        unresolved_compile_includes: metadata.unresolved_includes,
        skipped_imports: metadata.skipped_imports,
        project_references: static_project_references(project_dir, source),
        package_references,
        usings: usings::static_usings(xml, source),
        import_directory_build_props: usings::directory_build_import_enabled(
            source,
            "ImportDirectoryBuildProps",
        ),
        import_directory_build_targets: usings::directory_build_import_enabled(
            source,
            "ImportDirectoryBuildTargets",
        ),
        ..Default::default()
    }
}

fn static_compile_files(
    project_dir: &Path,
    xml: &str,
    source: &str,
    all_files: &[PathBuf],
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    metadata: &mut compile_items::Metadata,
) -> BTreeSet<PathBuf> {
    let mut files = if default_compile_items_enabled(source) {
        default_compile_files(all_files, project_dir)
    } else {
        BTreeSet::new()
    };
    compile_items::apply(xml, project_dir, all_files, sources, &mut files, metadata);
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

fn static_project_references(project_dir: &Path, source: &str) -> BTreeSet<PathBuf> {
    static_path_includes(project_dir, source, "ProjectReference")
}

fn static_path_includes(project_dir: &Path, source: &str, element: &str) -> BTreeSet<PathBuf> {
    static_path_items(project_dir, source, element, "Include")
}

fn static_path_items(
    project_dir: &Path,
    source: &str,
    element: &str,
    attribute: &str,
) -> BTreeSet<PathBuf> {
    static_item_values(source, element, attribute)
        .into_iter()
        .map(|value| resolve_msbuild_path(project_dir, &value))
        .collect()
}

fn static_package_references(source: &str) -> BTreeSet<String> {
    static_item_values(source, "PackageReference", "Include")
}

fn static_item_values(source: &str, element: &str, attribute: &str) -> BTreeSet<String> {
    let re = static_item_regex(element, attribute);
    re.captures_iter(source)
        .flat_map(|cap| {
            cap.get(1)
                .map(|value| {
                    value
                        .as_str()
                        .split(';')
                        .map(str::trim)
                        .filter(|value| !value.is_empty())
                        .map(str::to_string)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        })
        .collect()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod review_tests;
