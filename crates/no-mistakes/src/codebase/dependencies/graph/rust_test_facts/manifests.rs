use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
pub(super) struct Manifest {
    package: Option<Named>,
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
struct Named {
    name: Option<String>,
    edition: Option<toml::Value>,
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
    pub(super) library: PathBuf,
    automatic_targets: [(&'static str, bool); 4],
}

impl Manifest {
    pub(super) fn package(
        self,
        directory: &Path,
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
        roots.insert(library.clone());
        let legacy = package
            .edition
            .as_ref()
            .is_none_or(|edition| edition.as_str() == Some("2015"));
        let discover_bins = package.autobins.unwrap_or(!legacy || self.bin.is_empty());
        let discover_tests = package.autotests.unwrap_or(!legacy || self.test.is_empty());
        let discover_examples = package
            .autoexamples
            .unwrap_or(!legacy || self.example.is_empty());
        let discover_benches = package
            .autobenches
            .unwrap_or(!legacy || self.bench.is_empty());
        if discover_bins {
            roots.insert(directory.join("src/main.rs"));
        }
        for (target_directory, targets) in [
            ("src/bin", self.bin),
            ("examples", self.example),
            ("tests", self.test),
            ("benches", self.bench),
        ] {
            for target in targets {
                for path in target_sources(directory, target_directory, &name, target) {
                    if target_directory == "tests" {
                        tests.insert(path.clone());
                    }
                    roots.insert(path);
                }
            }
        }
        Some(Package {
            library_name,
            library,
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
    pub(super) fn inferred_root(&self, file: &Path, owner: &Path) -> bool {
        self.automatic_targets.iter().any(|(directory, enabled)| {
            *enabled
                && file
                    .strip_prefix(owner.join(directory))
                    .is_ok_and(|relative| {
                        let depth = relative.components().count();
                        depth == 1 || (depth == 2 && relative.ends_with("main.rs"))
                    })
        })
    }
}

fn target_sources(owner: &Path, directory: &str, package: &str, target: Target) -> Vec<PathBuf> {
    if let Some(path) = target.path {
        return vec![normalize_path(&owner.join(path))];
    }
    let Some(name) = target.name else {
        return Vec::new();
    };
    let base = owner.join(directory).join(&name);
    let mut candidates = vec![
        owner.join(directory).join(format!("{name}.rs")),
        base.join("main.rs"),
    ];
    if directory == "src/bin" && name == package {
        candidates.push(owner.join("src/main.rs"));
    }
    candidates
}
