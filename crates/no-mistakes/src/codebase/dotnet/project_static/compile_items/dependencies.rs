use super::super::super::msbuild_paths::{has_msbuild_expression, resolve_msbuild_dir_expression};
use super::{Items, Node, Path, PathBuf};

impl Items<'_> {
    pub(super) fn project_item(&mut self, item: Node<'_, '_>, base: &Path, item_uncertainty: u8) {
        let name = item.tag_name().name();
        let build_input = super::build_inputs::is_build_input(name);
        let reference = name.eq_ignore_ascii_case("ProjectReference");
        if self.metadata.resources.copies_only && !build_input && !reference {
            return;
        }
        if build_input {
            self.item_operations += 1;
            self.build_input(item, base, item_uncertainty);
        } else if name.eq_ignore_ascii_case("Compile") {
            self.item_operations += 1;
            self.compile(item, item_uncertainty);
        } else if name.eq_ignore_ascii_case("PackageReference") {
            self.item_operations += 1;
            self.package_reference(item, item_uncertainty);
        } else if name.eq_ignore_ascii_case("GlobalPackageReference") {
            self.item_operations += 1;
            self.global_package_reference(item, item_uncertainty);
        } else if reference {
            self.item_operations += 1;
            self.project_reference(item, base, item_uncertainty);
        }
    }

    pub(super) fn package_reference(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        apply_package_item(
            &mut self.package_references,
            &mut self.unresolved_package_references,
            &self.properties,
            item,
            uncertainty != 0 || !self.metadata.skipped_imports.is_empty(),
        );
    }

    pub(super) fn global_package_reference(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        apply_package_item(
            &mut self.global_package_references,
            &mut self.unresolved_global_package_references,
            &self.properties,
            item,
            uncertainty != 0 || !self.metadata.skipped_imports.is_empty(),
        );
    }

    pub(super) fn finalize_dependencies(&mut self) {
        self.metadata
            .package_references
            .append(&mut self.package_references);
        self.metadata
            .unresolved_package_references
            .append(&mut self.unresolved_package_references);
        if self.manage_central_versions != Some(false) {
            self.metadata
                .package_references
                .append(&mut self.global_package_references);
            self.metadata
                .unresolved_package_references
                .append(&mut self.unresolved_global_package_references);
        }
    }

    pub(super) fn project_reference(&mut self, item: Node<'_, '_>, base: &Path, uncertainty: u8) {
        if let Some(include) = super::properties::attribute_list(item, "Include", &self.properties)
        {
            for part in split_nonempty(&include) {
                match resolve_ref_path(base, self.directory, part) {
                    Some(path) => {
                        self.metadata.project_references.insert(path);
                    }
                    None => {
                        self.metadata
                            .unresolved_project_references
                            .insert(part.to_string());
                    }
                }
            }
        }
        if uncertainty != 0 || !self.metadata.skipped_imports.is_empty() {
            return;
        }
        if let Some(remove) = super::properties::attribute_list(item, "Remove", &self.properties) {
            for part in split_nonempty(&remove) {
                if part.contains(['*', '?']) {
                    continue;
                }
                if let Some(path) = resolve_ref_path(base, self.directory, part) {
                    self.metadata.project_references.remove(&path);
                }
            }
        }
    }
}

fn apply_package_item(
    packages: &mut std::collections::BTreeSet<String>,
    unresolved: &mut std::collections::BTreeSet<String>,
    properties: &std::collections::BTreeMap<String, String>,
    item: Node<'_, '_>,
    skip_remove: bool,
) {
    if let Some(include) = super::properties::attribute_list(item, "Include", properties) {
        for part in split_nonempty(&include) {
            if has_msbuild_expression(part) {
                unresolved.insert(part.to_string());
            } else {
                packages.insert(part.to_string());
            }
        }
    }
    if skip_remove {
        return;
    }
    if let Some(remove) = super::properties::attribute_list(item, "Remove", properties) {
        for part in split_nonempty(&remove) {
            if has_msbuild_expression(part) || part.contains(['*', '?']) {
                continue;
            }
            packages.retain(|pkg| !pkg.eq_ignore_ascii_case(part));
        }
    }
}

fn split_nonempty(list: &str) -> impl Iterator<Item = &str> {
    list.split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty())
}

fn resolve_ref_path(base: &Path, project_dir: &Path, part: &str) -> Option<PathBuf> {
    let lower = part.to_ascii_lowercase();
    if lower.starts_with("$(msbuildthisfiledirectory)")
        || lower.starts_with("$(msbuildprojectdirectory)")
    {
        return resolve_msbuild_dir_expression(base, Some(project_dir), part);
    }
    if has_msbuild_expression(part) {
        return None;
    }
    Some(crate::codebase::dotnet::resolve_msbuild_path(
        project_dir,
        part,
    ))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "dependencies_tests.rs"]
mod tests;
