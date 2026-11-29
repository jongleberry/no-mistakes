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
}

#[derive(Deserialize)]
struct Target {
    name: Option<String>,
    path: Option<PathBuf>,
}

pub(super) struct Package {
    pub(super) library_name: String,
    pub(super) library: PathBuf,
}

impl Manifest {
    pub(super) fn package(
        self,
        directory: &Path,
        roots: &mut PathSet,
        tests: &mut PathSet,
    ) -> Option<Package> {
        let name = self.package?.name?;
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
        tests.extend(
            self.test
                .iter()
                .filter_map(|target| target.path.as_ref())
                .map(|path| normalize_path(&directory.join(path))),
        );
        roots.extend(
            self.bin
                .into_iter()
                .chain(self.example)
                .chain(self.test)
                .chain(self.bench)
                .filter_map(|target| target.path)
                .map(|path| normalize_path(&directory.join(path))),
        );
        Some(Package {
            library_name,
            library,
        })
    }
}

pub(super) fn root_source(file: &Path, owner: &Path, explicit: &PathSet) -> bool {
    explicit.contains(file)
        || file == owner.join("src/lib.rs")
        || file == owner.join("src/main.rs")
        || file
            .parent()
            .is_some_and(|directory| directory == owner.join("tests"))
        || (file.file_name().is_some_and(|name| name == "main.rs")
            && file.starts_with(owner.join("tests")))
        || file
            .parent()
            .is_some_and(|directory| directory == owner.join("src/bin"))
        || (file.ends_with("main.rs")
            && file
                .strip_prefix(owner.join("src/bin"))
                .is_ok_and(|path| path.components().count() == 2))
}
