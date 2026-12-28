use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) const FIELDS: [VitestSetupField; 3] = [
    VitestSetupField::Runner,
    VitestSetupField::Environment,
    VitestSetupField::SnapshotEnvironment,
];

pub(super) fn field(name: Option<&str>) -> Option<VitestSetupField> {
    FIELDS
        .into_iter()
        .find(|field| Some(field.as_str()) == name)
}

pub(super) fn declaration(
    field: VitestSetupField,
    path: &Path,
    declaration_line: u32,
    specifier: Option<String>,
) -> VitestSetupDependency {
    VitestSetupDependency {
        field,
        specifier,
        dynamic_expression: None,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: None,
        config_extends_provenance: false,
        resolved_path: None,
        resolution_base: path.parent().unwrap_or(Path::new(".")).to_path_buf(),
        declaration_path: path.to_path_buf(),
        declaration_line,
        trigger_paths: BTreeSet::from([path.to_path_buf()]),
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers: BTreeSet::new(),
        transitive_trigger_paths: BTreeSet::new(),
    }
}

// Keep even built-in values until after merging: a built-in overrides an inherited module.
#[derive(Clone, Default)]
pub(in crate::integration_tests::test_config) struct Modules {
    fields: BTreeMap<VitestSetupField, ModuleValues>,
}

#[derive(Clone, Default)]
struct ModuleValues {
    // A definite write shadows the parent even if its value cannot be read.
    definite: Option<Vec<VitestSetupDependency>>,
    possible: Vec<VitestSetupDependency>,
}

impl Modules {
    pub(super) fn insert(&mut self, field: VitestSetupField, values: Vec<VitestSetupDependency>) {
        self.fields.insert(
            field,
            ModuleValues {
                definite: Some(values),
                possible: Vec::new(),
            },
        );
    }

    pub(super) fn conditional(&mut self, dependency: VitestSetupDependency) {
        self.fields
            .entry(dependency.field)
            .or_default()
            .possible
            .push(dependency);
    }

    pub(super) fn extend(&mut self, next: Self) {
        for (field, values) in next.fields {
            if values.definite.is_some() {
                self.fields.insert(field, values);
            } else {
                self.fields
                    .entry(field)
                    .or_default()
                    .possible
                    .extend(values.possible);
            }
        }
    }

    pub(super) fn definite_mut(
        &mut self,
    ) -> impl Iterator<Item = (&VitestSetupField, &mut Vec<VitestSetupDependency>)> {
        self.fields
            .iter_mut()
            .filter_map(|(field, values)| Some((field, values.definite.as_mut()?)))
    }
}

impl ModuleValues {
    fn dependencies(mut self) -> impl Iterator<Item = VitestSetupDependency> {
        // A conditional spread falls back within the project root. Keep the
        // declaration-relative candidate too when the config sits outside it.
        if let Some(spread) = self.possible.first_mut() {
            for known in self.definite.iter().flatten() {
                if let Some(name) = known.specifier.as_deref().filter(|s| s.starts_with("./")) {
                    spread
                        .trigger_paths
                        .insert(known.resolution_base.join(name));
                }
            }
        }
        self.definite.into_iter().flatten().chain(self.possible)
    }
}

fn setup_specifier(field: VitestSetupField, name: String) -> Option<String> {
    match (field, name.as_str()) {
        (VitestSetupField::Runner, "vitest/runners")
        | (VitestSetupField::Environment, "node" | "jsdom" | "happy-dom" | "edge-runtime") => None,
        (VitestSetupField::Environment, value)
            if !value.starts_with('.') && !Path::new(value).is_absolute() =>
        {
            Some(format!("vitest-environment-{value}"))
        }
        _ => Some(name),
    }
}

pub(super) fn dependencies(modules: Modules) -> Vec<VitestSetupDependency> {
    modules
        .fields
        .into_values()
        .flat_map(ModuleValues::dependencies)
        .filter_map(|mut dependency| {
            let field = dependency.field;
            if let Some(name) = dependency.specifier.take() {
                dependency.specifier = Some(setup_specifier(field, name)?);
            }
            dependency.conservative_specifiers = dependency
                .conservative_specifiers
                .into_iter()
                .filter_map(|name| setup_specifier(field, name))
                .collect();
            Some(dependency)
        })
        .collect()
}
