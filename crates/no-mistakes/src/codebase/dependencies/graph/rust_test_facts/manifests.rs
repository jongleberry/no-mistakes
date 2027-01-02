use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, PathSet};
mod package;
mod targets;
mod targets_extract;
pub(super) mod workspace_deps;
pub(super) mod workspace_deps_resolve;
pub(super) use package::Package;
use serde::Deserialize;
use std::path::{Path, PathBuf};
pub(super) use targets::include_inferred_targets;
use targets::{library_source, target_sources, Target};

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
    build: Option<toml::Value>,
    autolib: Option<bool>,
    autobins: Option<bool>,
    autoexamples: Option<bool>,
    autotests: Option<bool>,
    autobenches: Option<bool>,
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
        let edition = match package.edition.as_ref() {
            Some(value) if value.get("workspace").and_then(toml::Value::as_bool) == Some(true) => {
                inherited_edition
            }
            Some(value) => value.as_str(),
            None => Some("2015"),
        };
        let legacy = edition == Some("2015");
        let library = (self.lib.is_some() || package.autolib != Some(false))
            .then(|| library_source(directory, self.lib.as_ref(), &library_name, legacy, files));
        let has_library =
            self.lib.is_some() || library.as_ref().is_some_and(|path| files.contains(path));
        roots.extend(library.iter().cloned());
        let mut target_editions = fx_map();
        if let (Some(path), Some(edition)) = (
            &library,
            self.lib.as_ref().and_then(|lib| lib.edition.as_deref()),
        ) {
            target_editions.insert(path.clone(), edition == "2015");
        }
        let discover_bins = package.autobins.unwrap_or(!legacy || self.bin.is_empty());
        let discover_tests = package.autotests.unwrap_or(!legacy || self.test.is_empty());
        let discover_examples = package
            .autoexamples
            .unwrap_or(!legacy || self.example.is_empty());
        let discover_benches = package
            .autobenches
            .unwrap_or(!legacy || self.bench.is_empty());
        let mut displaced_targets = PathSet::default();
        let mut non_test_bench_entries = PathSet::default();
        let mut tested_bench_entries = PathSet::default();
        let mut non_test_example_entries = PathSet::default();
        for (target_directory, targets) in [
            ("src/bin", self.bin),
            ("examples", self.example),
            ("tests", self.test),
            ("benches", self.bench),
        ] {
            for target in targets {
                target.record_displacements(
                    directory,
                    target_directory,
                    &name,
                    &mut displaced_targets,
                );
                let target_legacy = target.edition.as_deref().map(|edition| edition == "2015");
                let target_tested = target.test == Some(true);
                for path in target_sources(
                    directory,
                    target_directory,
                    &name,
                    target,
                    legacy,
                    has_library,
                    files,
                ) {
                    if target_directory == "tests" {
                        tests.insert(path.clone());
                    } else if target_directory == "benches" {
                        if target_tested {
                            tested_bench_entries.insert(path.clone());
                        } else {
                            non_test_bench_entries.insert(path.clone());
                        }
                    } else if target_directory == "examples" && !target_tested {
                        non_test_example_entries.insert(path.clone());
                    }
                    if let Some(legacy) = target_legacy {
                        target_editions.insert(path.clone(), legacy);
                    }
                    roots.insert(path);
                }
            }
        }
        non_test_bench_entries.retain(|path| !tested_bench_entries.contains(path));
        let main = crate::config::resolve(directory, Path::new("src/main.rs"));
        if discover_bins && !displaced_targets.contains(&main) {
            roots.insert(main);
        }
        Some(Package {
            library_name,
            library,
            legacy,
            target_editions,
            displaced_targets,
            automatic_targets: [
                ("src/bin", discover_bins),
                ("tests", discover_tests),
                ("examples", discover_examples),
                ("benches", discover_benches),
            ],
            non_test_bench_entries,
            tested_bench_entries,
            non_test_example_entries,
        })
    }
}
