//! Whether `node_modules` answers a bare specifier, as TypeScript looks it up
//! after an alias or `baseUrl` found no file.
use super::{exports, package_name};
use crate::source_access::{JsonLoadError, SourceAccess};
use crate::ts_resolver::{resolve_import, strip_specifier_query_fragment, TsConfig};
use no_mistakes_invocation::RepoPath;
use std::io::ErrorKind;
use std::path::Path;

/// What the `node_modules` folders above a file hold for a specifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstalledPackage {
    /// The package is installed and has the path.
    Found,
    /// The package is installed, but has no such path.
    MissingPath,
    NotInstalled,
}

/// Look `specifier` up in every `node_modules` above `importer`, as the package
/// itself and as its `@types` package.
pub fn installed_package(
    specifier: &str,
    importer: &Path,
    sources: &dyn SourceAccess,
) -> InstalledPackage {
    let Some((name, subpath, types_name)) = package_name(strip_specifier_query_fragment(specifier))
    else {
        return InstalledPackage::NotInstalled;
    };
    let mut answer = InstalledPackage::NotInstalled;
    for directory in importer.ancestors().skip(1) {
        let modules = directory.join("node_modules");
        for package in [
            modules.join(&name),
            modules.join("@types").join(&types_name),
        ] {
            if !package.is_dir() {
                continue;
            }
            if subpath.is_empty() || has_path(&package, &subpath, importer, sources) {
                return InstalledPackage::Found;
            }
            answer = InstalledPackage::MissingPath;
        }
    }
    answer
}

/// `exports` names the path, or the file exists. `moduleResolution: node` reads
/// the file even where `exports` hides it.
fn has_path(package: &Path, subpath: &str, importer: &Path, sources: &dyn SourceAccess) -> bool {
    match sources.parse_json_path(&RepoPath::resolve_os_path(package, "package.json")) {
        Ok(manifest) => {
            // A `typesVersions` map depends on the compiler version.
            if manifest.get("typesVersions").is_some()
                || manifest
                    .get("exports")
                    .is_some_and(|value| exports::names_subpath(value, subpath))
            {
                return true;
            }
        }
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
        // A manifest that cannot be read does not prove that the path is missing.
        Err(_) => return true,
    }
    let path = RepoPath::resolve_os_path(package, subpath);
    path.join("package.json").is_file()
        || path
            .to_str()
            .is_some_and(|path| resolve_import(path, importer, &TsConfig::default()).is_some())
}
