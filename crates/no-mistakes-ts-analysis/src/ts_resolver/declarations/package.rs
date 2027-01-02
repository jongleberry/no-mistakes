use crate::source_access::{JsonLoadError, SourceAccess};
use no_mistakes_invocation::RepoPath;
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

#[path = "package_conditions.rs"]
mod conditions;
#[path = "package_context.rs"]
mod context;
#[path = "package_exports.rs"]
mod exports;
#[path = "package_installed.rs"]
mod installed_package;
#[path = "package_installed_subpath.rs"]
mod installed_package_subpath;
#[path = "package_mode.rs"]
mod mode;
#[path = "package_name.rs"]
mod name;
#[path = "package_paths.rs"]
mod paths;
#[path = "package_source.rs"]
mod source;
pub use installed_package::{installed_package, installed_package_with_options, InstalledPackage};
pub use installed_package_subpath::DiskProbeOptions;
pub use name::package_name;
pub use source::{matches_runtime_export, resolve_source};

pub fn exports_subpath_files(exports: &serde_json::Value, subpath: &str) -> Option<Vec<String>> {
    exports::subpath_files(exports, subpath).ok()
}

pub fn resolve_in_context(
    specifier: &str,
    importer: &Path,
    consumer_root: &Path,
    sources: &dyn SourceAccess,
) -> Option<PathBuf> {
    let mode = mode::ConditionMode::for_importer(importer);
    let importer = lookup_context(specifier, importer, consumer_root)?;
    let consumer_root = std::fs::canonicalize(consumer_root).ok()?;
    if specifier.starts_with("./") || specifier.starts_with("../") {
        return paths::declaration(&importer.parent()?.join(specifier), sources).ok()?;
    }
    let (name, subpath, types_name) = package_name(specifier)?;
    let compiler_root = conditions::compiler_search_root(&importer, &consumer_root);
    let directories: Vec<_> = importer
        .parent()?
        .ancestors()
        .map(|parent| parent.join("node_modules"))
        .collect();
    for modules in &directories {
        let root = modules.join(&name);
        if !installed(&root).ok()? {
            continue;
        }
        if let Some(path) = entry(&root, &subpath, compiler_root, mode, sources).ok()? {
            return Some(path);
        }
        // An installed nearer package shadows outer versions, even without types.
        break;
    }
    if name.starts_with("@types/") {
        return None;
    }
    for modules in directories {
        let root = modules.join("@types").join(&types_name);
        if installed(&root).ok()? {
            return entry(&root, &subpath, compiler_root, mode, sources).ok()?;
        }
    }
    None
}

/// Types entry of a package that lives in the workspace at `package_dir`, found
/// through its `exports`/`types` the way `resolve_in_context` finds an installed one.
pub fn resolve_in_package_dir(
    specifier: &str,
    importer: &Path,
    package_dir: &Path,
    consumer_root: &Path,
    sources: &dyn SourceAccess,
) -> Option<PathBuf> {
    let mode = mode::ConditionMode::for_importer(importer);
    let consumer_root = std::fs::canonicalize(consumer_root).ok()?;
    let (_, subpath, _) = package_name(specifier)?;
    let compiler_root = conditions::canonical_compiler_root(importer, &consumer_root);
    entry(package_dir, &subpath, &compiler_root, mode, sources).ok()?
}

fn installed(path: &Path) -> Result<bool, ()> {
    match std::fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(()),
    }
}

fn entry(
    root: &Path,
    subpath: &str,
    consumer_root: &Path,
    mode: mode::ConditionMode,
    sources: &dyn SourceAccess,
) -> Result<Option<PathBuf>, ()> {
    // parse_json_path shares both the read_path result and JSON parse slot.
    let manifest = match sources.parse_json_path(&RepoPath::resolve_os_path(root, "package.json")) {
        Ok(manifest) => manifest,
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {
            return default_entry(root, subpath, sources);
        }
        Err(_) => return Err(()),
    };
    let object = manifest.as_object().ok_or(())?;
    // Version-dependent type maps need a compiler-version projection we do not own.
    let exports = object.get("exports").filter(|value| !value.is_null());
    if exports.is_none() && object.contains_key("typesVersions") {
        return Err(());
    }
    if let Some(value) = exports {
        let (typed, targets) = exports::targets(value, subpath, consumer_root, mode, sources)?;
        let mut resolved = None;
        let mut absent = false;
        let mut known = false;
        for target in targets {
            let path = contained(root, &target.path, true)?;
            let found = paths::declaration(&path, sources)?;
            if target.required && found.is_none() {
                return Err(());
            }
            match found {
                Some(path) => {
                    known |= target.known;
                    if resolved.as_ref().is_some_and(|prior| prior != &path) {
                        return Err(());
                    }
                    resolved = Some(path);
                }
                None => absent = true,
            }
        }
        // Missing runtime sidecars cannot defeat an explicit types declaration.
        // Without types, mixed absence/presence makes @types fallback ambiguous.
        if resolved.is_some() && (!known || (!typed && absent)) {
            return Err(());
        }
        return Ok(resolved);
    }
    if subpath.is_empty() {
        if let Some(value) = object.get("types").or_else(|| object.get("typings")) {
            return required(&contained(root, value.as_str().ok_or(())?, false)?, sources);
        }
    }
    if subpath.is_empty() {
        if let Some(main) = object.get("main") {
            let main = contained(root, main.as_str().ok_or(())?, false)?;
            if !matches!(
                main.extension().and_then(|extension| extension.to_str()),
                Some("js" | "mjs" | "cjs")
            ) {
                return Err(());
            }
            return paths::declaration(&main, sources);
        }
    }
    default_entry(root, subpath, sources)
}

fn default_entry(
    root: &Path,
    subpath: &str,
    sources: &dyn SourceAccess,
) -> Result<Option<PathBuf>, ()> {
    let entry = if subpath.is_empty() { "index" } else { subpath };
    let target = RepoPath::resolve_os_path(root, entry);
    paths::declaration(&target, sources)
}

fn contained(root: &Path, target: &str, export: bool) -> Result<PathBuf, ()> {
    if target.is_empty() || target.contains(['\\', '*']) || (export && !target.starts_with("./")) {
        return Err(());
    }
    let path = Path::new(target);
    if path.components().any(|part| {
        matches!(
            part,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(());
    }
    Ok(RepoPath::resolve_os_path(root, target))
}

fn required(path: &Path, sources: &dyn SourceAccess) -> Result<Option<PathBuf>, ()> {
    paths::declaration(path, sources)?.map(Some).ok_or(())
}

pub fn lookup_context(specifier: &str, importer: &Path, consumer_root: &Path) -> Option<PathBuf> {
    context::lookup_importer(specifier, importer, consumer_root)
}
