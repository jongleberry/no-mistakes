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
pub(in crate::integration_tests::test_config) type Modules =
    BTreeMap<VitestSetupField, Vec<VitestSetupDependency>>;

pub(super) fn dependencies(modules: Modules) -> Vec<VitestSetupDependency> {
    modules
        .into_values()
        .flatten()
        .filter_map(|mut dependency| {
            if let Some(name) = &mut dependency.specifier {
                match (dependency.field, name.as_str()) {
                    (
                        VitestSetupField::Runner,
                        "vitest/runners" | "vitest" | "benchmark" | "test" | "default",
                    )
                    | (
                        VitestSetupField::Environment,
                        "node" | "jsdom" | "happy-dom" | "edge-runtime",
                    ) => return None,
                    (VitestSetupField::Environment, value)
                        if !value.starts_with('.') && !Path::new(value).is_absolute() =>
                    {
                        *name = format!("vitest-environment-{value}");
                    }
                    _ => {}
                }
            }
            Some(dependency)
        })
        .collect()
}
