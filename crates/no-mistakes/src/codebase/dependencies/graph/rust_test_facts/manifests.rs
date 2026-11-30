use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
mod targets;
use serde::Deserialize;
use std::path::{Path, PathBuf};
pub(super) use targets::include_inferred_targets;
use targets::{conventional_targets, target_sources};

#[derive(Deserialize)]
pub(super) struct Manifest {
    package: Option<Named>,
    workspace: Option<Workspace>,
    lib: Option<Target>,
    #[serde(default)]
    bin: Vec<Target>,
    #[serde(default)]
    example: Vec<Target>,
    #[serde(default)]
    test: Vec<Target>,
    #[serde(default)]
    bench: Vec<Target>,
}

#[derive(Deserialize)]
struct Workspace {
    package: Option<Named>,
}

#[derive(Deserialize)]
struct Named {
    name: Option<String>,
    edition: Option<toml::Value>,
    workspace: Option<PathBuf>,
    autolib: Option<bool>,
    autobins: Option<bool>,
    autoexamples: Option<bool>,
    autotests: Option<bool>,
    autobenches: Option<bool>,
}

#[derive(Deserialize)]
struct Target {
    name: Option<String>,
    path: Option<PathBuf>,
}

pub(super) struct Package {
    pub(super) library_name: String,
    pub(super) library: Option<PathBuf>,
    pub(super) legacy: bool,
    displaced_targets: PathSet,
    automatic_targets: [(&'static str, bool); 4],
}

impl Manifest {
    pub(super) fn workspace_edition(&self) -> Option<&str> {
        self.workspace
            .as_ref()?
            .package
            .as_ref()?
            .edition
            .as_ref()?
            .as_str()
    }

    pub(super) fn is_workspace(&self) -> bool {
        self.workspace.is_some()
    }

    pub(super) fn workspace_path(&self, directory: &Path) -> Option<PathBuf> {
        self.package
            .as_ref()?
            .workspace
            .as_ref()
            .map(|path| normalize_path(&directory.join(path)))
    }

    pub(super) fn package(
        self,
        directory: &Path,
        inherited_edition: Option<&str>,
        files: &PathSet,
        roots: &mut PathSet,
        tests: &mut PathSet,
    ) -> Option<Package> {
        let package = self.package?;
        let name = package.name?;
        let library_name = self
            .lib
            .as_ref()
            .and_then(|lib| lib.name.as_deref())
            .unwrap_or(&name)
            .replace('-', "_");
        let library = self
            .lib
            .as_ref()
            .and_then(|lib| lib.path.as_ref())
            .map_or_else(
                || directory.join("src/lib.rs"),
                |path| normalize_path(&directory.join(path)),
            );
        let library = (self.lib.is_some() || package.autolib != Some(false)).then_some(library);
        roots.extend(library.iter().cloned());
        let edition = match package.edition.as_ref() {
            Some(value) if value.get("workspace").and_then(toml::Value::as_bool) == Some(true) => {
                inherited_edition
            }
            Some(value) => value.as_str(),
            None => Some("2015"),
        };
        let legacy = edition == Some("2015");
        let discover_bins = package.autobins.unwrap_or(!legacy || self.bin.is_empty());
        let discover_tests = package.autotests.unwrap_or(!legacy || self.test.is_empty());
        let discover_examples = package
            .autoexamples
            .unwrap_or(!legacy || self.example.is_empty());
        let discover_benches = package
            .autobenches
            .unwrap_or(!legacy || self.bench.is_empty());
        let mut displaced_targets = PathSet::default();
        for (target_directory, targets) in [
            ("src/bin", self.bin),
            ("examples", self.example),
            ("tests", self.test),
            ("benches", self.bench),
        ] {
            for target in targets {
                if target.path.is_some() {
                    if let Some(target_name) = &target.name {
                        displaced_targets.extend(conventional_targets(
                            directory,
                            target_directory,
                            &name,
                            target_name,
                        ));
                    }
                }
                for path in
                    target_sources(directory, target_directory, &name, target, legacy, files)
                {
                    if target_directory == "tests" {
                        tests.insert(path.clone());
                    }
                    roots.insert(path);
                }
            }
        }
        let main = directory.join("src/main.rs");
        if discover_bins && !displaced_targets.contains(&main) {
            roots.insert(main);
        }
        Some(Package {
            library_name,
            library,
            legacy,
            displaced_targets,
            automatic_targets: [
                ("src/bin", discover_bins),
                ("tests", discover_tests),
                ("examples", discover_examples),
                ("benches", discover_benches),
            ],
        })
    }
}

impl Package {
    pub(super) fn inferred_directory(&self, file: &Path, owner: &Path) -> Option<&'static str> {
        if self.displaced_targets.contains(file) {
            return None;
        }
        self.automatic_targets
            .iter()
            .find_map(|&(directory, enabled)| {
                let relative = enabled.then(|| file.strip_prefix(owner.join(directory)).ok())??;
                let depth = relative.components().count();
                (depth == 1 || depth == 2 && relative.ends_with("main.rs")).then_some(directory)
            })
    }
}
