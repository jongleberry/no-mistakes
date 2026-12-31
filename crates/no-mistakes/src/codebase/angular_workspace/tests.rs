// no-mistakes-disable-file test-correspondence: exercises the shared Angular workspace model through its saved fixtures
use super::parse::{parse_jsonc, project_from_value};
use super::replacements::Layer;
use super::{AngularWorkspace, BuildChoice, BuildVariant};
use std::path::{Path, PathBuf};

fn workspace(case: &str) -> AngularWorkspace {
    let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/angular-file-replacements")
        .join(case);
    let manifest = dir.join("angular.json");
    let value = parse_jsonc(&std::fs::read_to_string(&manifest).unwrap()).unwrap();
    let projects = value["projects"].as_object().unwrap();
    AngularWorkspace {
        projects: projects
            .iter()
            .map(|(name, project)| {
                let root = project["root"].as_str().unwrap_or("");
                project_from_value(name, project, &dir, Path::new(root))
            })
            .collect(),
        unreadable: Vec::new(),
    }
}

fn variant(project: &str, layer: Layer) -> BuildVariant {
    BuildVariant {
        project: project.to_string(),
        target: "build".to_string(),
        layer,
    }
}

fn choice(case: &str, project: &str, explicit: Option<&str>) -> BuildChoice {
    let runs = workspace(case).unit_test_runs(explicit);
    runs.into_iter()
        .find(|run| run.project == project)
        .unwrap()
        .build
}

fn configuration(name: &str) -> Layer {
    Layer::Configuration(name.to_string())
}

#[test]
fn omitted_build_target_builds_the_development_configuration() {
    assert_eq!(
        choice("two-apps", "atlas", None),
        BuildChoice::Declared(Some(variant("atlas", configuration("development"))))
    );
}

#[test]
fn build_target_without_configuration_uses_the_builds_default_or_its_options() {
    // `borealis:build` has no default configuration, so its options apply.
    assert_eq!(
        choice("two-apps", "borealis", None),
        BuildChoice::Declared(Some(variant("borealis", Layer::Options)))
    );
}

#[test]
fn test_default_and_explicit_configurations_overlay_the_test_options() {
    let harbor = |name: &str| BuildChoice::Declared(Some(variant("harbor", configuration(name))));
    assert_eq!(choice("ci-default", "harbor", None), harbor("production"));
    assert_eq!(
        choice("ci-default", "harbor", Some("local")),
        harbor("development")
    );
    assert_eq!(
        choice("ci-default", "harbor", Some("ci")),
        harbor("production")
    );
}

#[test]
fn missing_configurations_keep_every_array_of_the_build_possible() {
    assert!(matches!(
        choice("ci-default", "harbor", Some("nope")),
        BuildChoice::Possible { .. }
    ));
    assert!(matches!(
        choice("no-development", "pier", None),
        BuildChoice::Possible { project, target, .. } if project == "pier" && target == "build"
    ));
}

#[test]
fn a_run_that_is_not_unit_test_is_not_listed() {
    assert!(workspace("karma-only").unit_test_runs(None).is_empty());
}

#[test]
fn replacement_sets_keep_the_layer_and_the_declared_path() {
    let sets = workspace("two-apps").replacement_sets();
    let atlas: Vec<_> = sets
        .iter()
        .filter(|set| set.variant.project == "atlas")
        .map(|set| (set.variant.layer.clone(), set.entries.len()))
        .collect();
    assert_eq!(
        atlas,
        vec![
            (configuration("development"), 1),
            (configuration("production"), 2)
        ]
    );
    assert!(sets.iter().any(|set| set.variant.layer == Layer::Options
        && set.entries[0].declared == "libs/ledger/src/runtime.ts"));
}
