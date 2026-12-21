use super::super::super::msbuild_paths::{
    has_msbuild_expression, resolve_get_path_of_file_above, resolve_msbuild_dir_expression,
    GetPathResolution,
};
use super::scope::sdk_path;
use super::{attribute, Items, Node, Path, PathBuf, Phase, ResolvedImport};

impl Items<'_> {
    pub(super) fn package_reference(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        if let Some(include) = super::properties::attribute_list(item, "Include", &self.properties)
        {
            for part in split_nonempty(&include) {
                if has_msbuild_expression(part) {
                    self.metadata
                        .unresolved_package_references
                        .insert(part.to_string());
                } else {
                    self.metadata.package_references.insert(part.to_string());
                }
            }
        }
        if uncertainty != 0 || !self.metadata.skipped_imports.is_empty() {
            return;
        }
        if let Some(remove) = super::properties::attribute_list(item, "Remove", &self.properties) {
            for part in split_nonempty(&remove) {
                if has_msbuild_expression(part) || part.contains(['*', '?']) {
                    continue;
                }
                self.metadata
                    .package_references
                    .retain(|pkg| !pkg.eq_ignore_ascii_case(part));
            }
        }
    }

    pub(super) fn global_package_reference(&mut self, item: Node<'_, '_>, uncertainty: u8) {
        if self.manage_central_versions != Some(false) {
            self.package_reference(item, uncertainty);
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

    pub(super) fn resolve_import_target(
        &mut self,
        item: Node<'_, '_>,
        current: &Path,
        base: &Path,
        uncertainty: u8,
        phase: Phase,
    ) {
        let Some(value) = attribute(item, "Project") else {
            return;
        };
        if let Some(sdk) = attribute(item, "Sdk") {
            match sdk_path(value).as_str() {
                "sdk.props" => self.sdk_props(uncertainty, phase),
                "sdk.targets" => self.sdk_targets(uncertainty, phase),
                _ => {
                    let reason = format!(
                        "SDK `{}` import contents cannot be inspected statically",
                        sdk.trim()
                    );
                    self.note_skipped_import(Path::new(value), &reason, phase);
                }
            }
            return;
        }
        let resolved = match phase {
            Phase::Properties => {
                let outcome = self.compute_import_target(item, current, base, value);
                self.import_targets.push(outcome.clone());
                outcome
            }
            Phase::Items => {
                let index = self.import_target_at;
                self.import_target_at += 1;
                self.import_targets
                    .get(index)
                    .cloned()
                    .unwrap_or(ResolvedImport::OptionalMissing)
            }
        };
        match resolved {
            ResolvedImport::File(target) => self.import(target, uncertainty, phase),
            ResolvedImport::Skipped { path, reason } => {
                self.note_skipped_import(&path, reason, phase);
            }
            ResolvedImport::OptionalMissing => {}
        }
    }

    fn compute_import_target(
        &self,
        item: Node<'_, '_>,
        current: &Path,
        base: &Path,
        value: &str,
    ) -> ResolvedImport {
        let expanded = super::properties::attribute_list(item, "Project", &self.properties)
            .unwrap_or_else(|| value.to_string());
        if let Some(resolved) =
            resolve_get_path_of_file_above(current, &expanded, Some(self.directory), |path| {
                self.inventory_set.contains(path)
            })
        {
            return match resolved {
                GetPathResolution::Found(target) => ResolvedImport::File(target),
                GetPathResolution::NotFound if attribute(item, "Condition").is_none() => {
                    ResolvedImport::Skipped {
                        path: PathBuf::from(expanded),
                        reason: "no matching ancestor file was found in the file inventory",
                    }
                }
                GetPathResolution::NotFound => ResolvedImport::OptionalMissing,
                GetPathResolution::Unresolvable => ResolvedImport::Skipped {
                    path: PathBuf::from(expanded),
                    reason: "its GetPathOfFileAbove expression could not be resolved statically",
                },
            };
        }
        match resolve_msbuild_dir_expression(base, Some(self.directory), &expanded) {
            Some(target) => ResolvedImport::File(target),
            None => ResolvedImport::Skipped {
                path: PathBuf::from(expanded),
                reason: "its MSBuild path expression could not be resolved statically",
            },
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
