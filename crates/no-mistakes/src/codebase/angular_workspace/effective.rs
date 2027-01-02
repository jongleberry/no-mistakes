use super::model::{AngularTarget, AngularWorkspace, TargetKind};
use super::replacements::{declared_array, layer_value, BuildVariant, Layer};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Which replacement array a unit-test run builds with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BuildChoice {
    /// The array of this variant, or none when no layer declares one.
    Declared(Option<BuildVariant>),
    /// The build cannot be resolved (Angular would exit before running), so
    /// every array of the named build target in this workspace stays possible.
    Possible {
        workspace: PathBuf,
        project: String,
        target: String,
        reason: String,
    },
}

/// A `@angular/build:unit-test` target and the build its run uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTestRun {
    pub workspace: PathBuf,
    pub project: String,
    pub root: PathBuf,
    pub target: String,
    pub build: BuildChoice,
}

impl AngularWorkspace {
    /// Resolve each unit-test target as `ng test` does: configurations named by
    /// `explicit` (comma separated) or else the target's default overlay its
    /// options in order; `buildTarget` defaults to `::development`; the build
    /// then applies its own explicit or default configuration within the same
    /// workspace.
    pub fn unit_test_runs(&self, explicit: Option<&str>) -> Vec<UnitTestRun> {
        let mut runs = Vec::new();
        for project in &self.projects {
            for target in &project.targets {
                if target.kind != TargetKind::UnitTest {
                    continue;
                }
                runs.push(UnitTestRun {
                    workspace: project.base_dir.clone(),
                    project: project.name.clone(),
                    root: project.root.clone(),
                    target: target.name.clone(),
                    build: self.build_choice(&project.base_dir, &project.name, target, explicit),
                });
            }
        }
        runs
    }

    fn build_choice(
        &self,
        workspace: &Path,
        project: &str,
        test: &AngularTarget,
        explicit: Option<&str>,
    ) -> BuildChoice {
        let possible =
            |build_project: &str, build_target: &str, reason: String| BuildChoice::Possible {
                workspace: workspace.to_path_buf(),
                project: build_project.to_string(),
                target: build_target.to_string(),
                reason,
            };
        let names = match configuration_names(test, explicit) {
            Ok(names) => names,
            Err(reason) => return possible(project, "build", reason),
        };
        let build_target = test
            .options
            .as_ref()
            .into_iter()
            .chain(names.iter().filter_map(|name| test.configuration(name)))
            .filter_map(|layer| layer.get("buildTarget").and_then(Value::as_str))
            .next_back();
        let (build_project, build_name, configs) = split_build_target(build_target, project);
        let Some(build) = self
            .project(workspace, &build_project)
            .and_then(|found| found.target(&build_name))
            .filter(|found| matches!(found.kind, TargetKind::Build(_)))
        else {
            let reason =
                format!("build target {build_project}:{build_name} is not a known Angular build");
            return possible(&build_project, &build_name, reason);
        };
        let configs = match configs {
            Some(configs) => configs,
            None => build.default_configuration.iter().cloned().collect(),
        };
        if let Some(missing) = configs
            .iter()
            .find(|name| build.configuration(name).is_none())
        {
            let reason = format!(
                "configuration '{missing}' of {build_project}:{build_name} is not set in the workspace"
            );
            return possible(&build_project, &build_name, reason);
        }
        let mut layers =
            std::iter::once(Layer::Options).chain(configs.into_iter().map(Layer::Configuration));
        let winner = layers.rfind(|layer| declared_array(build, layer).is_some());
        BuildChoice::Declared(winner.map(|layer| BuildVariant {
            workspace: workspace.to_path_buf(),
            project: build_project,
            target: build_name,
            layer,
        }))
    }
}

fn configuration_names(
    test: &AngularTarget,
    explicit: Option<&str>,
) -> Result<Vec<String>, String> {
    let names: Vec<String> = match explicit {
        Some(list) => list
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .collect(),
        None => test.default_configuration.iter().cloned().collect(),
    };
    for name in &names {
        if layer_value(test, &Layer::Configuration(name.clone())).is_none() {
            return Err(format!(
                "configuration '{name}' of test target '{}' is not set",
                test.name
            ));
        }
    }
    Ok(names)
}

/// `project:target[:configurations]`; empty parts name the test's project and
/// the `build` target, and a missing value is `::development`.
fn split_build_target(value: Option<&str>, project: &str) -> (String, String, Option<Vec<String>>) {
    let mut parts = value.unwrap_or("::development").splitn(3, ':');
    let non_empty = |part: Option<&str>, fallback: &str| {
        part.filter(|part| !part.is_empty())
            .unwrap_or(fallback)
            .to_string()
    };
    let build_project = non_empty(parts.next(), project);
    let build_target = non_empty(parts.next(), "build");
    let configs = parts.next().map(|list| {
        list.split(',')
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .collect()
    });
    (build_project, build_target, configs)
}
