use super::super::super::msbuild_paths::{
    resolve_get_path_of_file_above, resolve_msbuild_dir_expression, GetPathResolution,
};
use super::directory_build::{self, Kind, TargetResolution};
use super::scope::sdk_path;
use super::{
    attribute, DirectoryBuildPath, Items, Node, Path, PathBuf, Phase, ResolvedImport, CONDITIONAL,
};

impl Items<'_> {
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
                GetPathResolution::NotFound
                    if attribute(item, "Condition").is_some_and(|cond| {
                        super::import_condition::condition_guards_missing_import(
                            cond, value, &expanded,
                        )
                    }) =>
                {
                    ResolvedImport::OptionalMissing
                }
                GetPathResolution::NotFound => ResolvedImport::Skipped {
                    path: PathBuf::from(expanded),
                    reason: "no matching ancestor file was found in the file inventory",
                },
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
    pub(super) fn sdk_props(&mut self, uncertainty: u8, phase: Phase) {
        // SDK defaults are added after Directory.Build.props and
        // Directory.Packages.props (NuGet.props), before project items.
        self.inherited_directory_build(Kind::Props, uncertainty, phase);
        self.inherited_file(
            "Directory.Packages.props",
            self.packages,
            None,
            uncertainty,
            phase,
        );
        if phase != Phase::Items {
            return;
        }
        if uncertainty == 0 && !self.defaults_unproven {
            for path in &self.defaults {
                self.metadata.widened.remove(path);
                self.metadata.speculative.remove(path);
            }
        }
        self.add_resource_defaults();
        self.add_build_input_defaults();
        self.files.append(&mut self.defaults);
    }

    pub(super) fn sdk_targets(&mut self, uncertainty: u8, phase: Phase) {
        self.inherited_directory_build(Kind::Targets, uncertainty, phase);
    }

    fn inherited_directory_build(&mut self, kind: Kind, uncertainty: u8, phase: Phase) {
        let enabled = match kind {
            Kind::Props => self.props,
            Kind::Targets => self.targets,
        };
        self.inherited_file(kind.file_name(), enabled, Some(kind), uncertainty, phase);
    }

    fn inherited_file(
        &mut self,
        name: &str,
        enabled: Option<bool>,
        kind: Option<Kind>,
        uncertainty: u8,
        phase: Phase,
    ) {
        let (enabled, override_path) = if phase == Phase::Properties {
            let path = match kind {
                Some(Kind::Props) => self.props_path.clone(),
                Some(Kind::Targets) => self.targets_path.clone(),
                None => DirectoryBuildPath::Auto,
            };
            self.import_resolutions.push((enabled, path.clone()));
            if enabled != Some(false) {
                match kind {
                    Some(Kind::Props) => self.metadata.directory_build_props_path = path.clone(),
                    Some(Kind::Targets) => {
                        self.metadata.directory_build_targets_path = path.clone();
                    }
                    None => {}
                }
            }
            (enabled, path)
        } else {
            let recorded = self.import_resolutions.get(self.import_at).cloned();
            self.import_at += 1;
            recorded.unwrap_or((enabled, DirectoryBuildPath::Auto))
        };
        if enabled == Some(false) {
            return;
        }
        let uncertain = if enabled.is_none() {
            uncertainty | CONDITIONAL
        } else {
            uncertainty
        };
        match directory_build::resolve_target(
            name,
            &override_path,
            self.directory,
            self.inventory_set,
        ) {
            TargetResolution::Found(path) => self.import(path, uncertain, phase),
            TargetResolution::Unresolved(raw) => {
                let prop = match kind {
                    Some(k) => k.property_name(),
                    None => name,
                };
                let reason = format!("{prop} could not be resolved statically");
                self.note_skipped_import(Path::new(&raw), &reason, phase);
                if phase == Phase::Properties {
                    self.fallback();
                }
            }
            TargetResolution::Absent => {}
        }
    }
}
