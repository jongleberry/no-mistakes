use super::{Items, Phase, CONDITIONAL};

impl Items<'_> {
    pub(super) fn sdk_props(&mut self, uncertainty: u8, phase: Phase) {
        // SDK defaults are added after Directory.Build.props, before project items.
        self.inherited("Directory.Build.props", self.props, uncertainty, phase);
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
        self.inherited(
            "Directory.Packages.props",
            self.packages_enabled(),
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
