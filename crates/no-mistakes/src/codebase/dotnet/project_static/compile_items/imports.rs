use super::super::super::msbuild_paths::{
    resolve_get_path_of_file_above, resolve_msbuild_dir_expression, GetPathResolution,
};
use super::scope::sdk_path;
use super::{attribute, Items, Node, Path, PathBuf, Phase, ResolvedImport, CONDITIONAL};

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
        self.inherited("Directory.Build.props", self.props, uncertainty, phase);
        self.inherited(
            "Directory.Packages.props",
            self.packages,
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
        self.files.append(&mut self.defaults);
    }

    pub(super) fn sdk_targets(&mut self, uncertainty: u8, phase: Phase) {
        self.inherited("Directory.Build.targets", self.targets, uncertainty, phase);
    }

    pub(super) fn inherited(
        &mut self,
        name: &str,
        enabled: Option<bool>,
        uncertainty: u8,
        phase: Phase,
    ) {
        // The item pass replays the switch from the property pass. A later
        // assignment must not skip an import that already happened.
        let enabled = if phase == Phase::Properties {
            self.import_switches.push(enabled);
            enabled
        } else {
            let recorded = self.import_switches.get(self.import_switch_at).copied();
            self.import_switch_at += 1;
            recorded.unwrap_or(enabled)
        };
        if enabled == Some(false) {
            return;
        }
        if let Some(path) = self
            .directory
            .ancestors()
            .map(|dir| dir.join(name))
            .find(|p| self.inventory_set.contains(p.as_path()))
        {
            let uncertain = if enabled.is_none() {
                uncertainty | CONDITIONAL
            } else {
                uncertainty
            };
            self.import(path, uncertain, phase);
        }
    }

    pub(super) fn fallback(&mut self) {
        self.props = None;
        self.targets = None;
        self.packages = None;
        self.manage_central_versions = None;
        self.defaults_unproven = true;
        // A later import may add an earlier removal back into Compile.
        self.possible_widened(super::super::default_compile_files(
            self.inventory,
            self.directory,
        ));
    }
}
