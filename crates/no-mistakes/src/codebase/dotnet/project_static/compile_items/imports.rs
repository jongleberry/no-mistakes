use super::directory_build::{self, Kind, TargetResolution};
use super::{DirectoryBuildPath, Items, Phase, CONDITIONAL};
use std::path::Path;

impl Items<'_> {
    pub(super) fn sdk_props(&mut self, uncertainty: u8, phase: Phase) {
        self.inherited_directory_build(Kind::Props, uncertainty, phase);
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
        self.inherited_directory_build(Kind::Targets, uncertainty, phase);
        self.inherited_file(
            "Directory.Packages.props",
            self.packages_enabled(),
            None,
            uncertainty,
            phase,
        );
    }

    fn packages_enabled(&self) -> Option<bool> {
        match (self.packages, self.manage_central_versions) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), _) => Some(true),
            (None, _) => None,
        }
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

    pub(super) fn invalidate_directory_build_paths(&mut self) {
        if matches!(self.props_path, DirectoryBuildPath::Explicit(_)) {
            self.props_path =
                DirectoryBuildPath::Unresolved("$(DirectoryBuildPropsPath)".to_string());
        }
        if matches!(self.targets_path, DirectoryBuildPath::Explicit(_)) {
            self.targets_path =
                DirectoryBuildPath::Unresolved("$(DirectoryBuildTargetsPath)".to_string());
        }
    }

    pub(super) fn fallback(&mut self) {
        self.props = None;
        self.targets = None;
        self.packages = None;
        self.manage_central_versions = None;
        self.invalidate_directory_build_paths();
        self.defaults_unproven = true;
        self.possible_widened(super::super::default_compile_files(
            self.inventory,
            self.directory,
        ));
    }
}
