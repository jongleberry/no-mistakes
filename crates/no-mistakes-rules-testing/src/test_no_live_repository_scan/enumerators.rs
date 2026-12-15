use super::config::Enumerator;
pub const FS_MODULES: &[&str] = &["fs", "fs/promises", "fs-extra"];
const FS_ENUMERATORS: &[&str] = &[
    "readdir",
    "readdirSync",
    "opendir",
    "opendirSync",
    "glob",
    "globSync",
];
pub const GLOB_MODULES: &[&str] = &["glob", "fast-glob", "tinyglobby", "globby"];
/// Exports of the glob packages that only inspect or rewrite a pattern.
const GLOB_PURE: &[&str] = &[
    "escapePath",
    "convertPathToPattern",
    "isDynamicPattern",
    "hasMagic",
    "escape",
    "unescape",
    "generateGlobTasks",
    "isGitIgnored",
];
/// Method names that enumerate when the receiver could not be resolved.
pub const UNRESOLVED_NAMES: &[&str] = &[
    "readdir",
    "readdirSync",
    "opendir",
    "opendirSync",
    "globSync",
];

pub fn fs_enumerator_name<'a>(module: &str, path: &'a str) -> Option<&'a str> {
    if !FS_MODULES.contains(&module) || (module == "fs/promises" && path.starts_with("promises.")) {
        return None;
    }
    let promises = module == "fs/promises" || path.starts_with("promises.");
    let name = path.strip_prefix("promises.").unwrap_or(path);
    (FS_ENUMERATORS.contains(&name) && (!promises || !name.ends_with("Sync"))).then_some(name)
}

/// A mocked method name that enumerates, so forwarding it is a pass-through.
pub fn spied_enumerator(name: &str, extra: &[Enumerator]) -> bool {
    FS_ENUMERATORS.contains(&name)
        || UNRESOLVED_NAMES.contains(&name)
        || extra
            .iter()
            .any(|extra| extra.export.as_deref() == Some(name))
}

pub fn enumerates(specifier: &str, export_path: &str, extra: &[Enumerator]) -> bool {
    let module = specifier.strip_prefix("node:").unwrap_or(specifier);
    let path = export_path.strip_prefix("default.").unwrap_or(export_path);
    let terminal = path.rsplit('.').next().unwrap_or(path);
    let builtin = if FS_MODULES.contains(&module) {
        fs_enumerator_name(module, path).is_some()
    } else {
        GLOB_MODULES.contains(&module) && !GLOB_PURE.contains(&terminal)
    };
    builtin
        || extra.iter().any(|extra| {
            extra.module.strip_prefix("node:").unwrap_or(&extra.module) == module
                && extra.export.as_deref().is_none_or(|export| export == path)
        })
}

/// An unresolved CommonJS binding can still expose a scanner through a child.
/// Only exports known to be plain reads or pattern helpers are safe to omit.
pub fn may_enumerate_export(specifier: &str, export_path: &str, extra: &[Enumerator]) -> bool {
    let module = specifier.strip_prefix("node:").unwrap_or(specifier);
    if extra.iter().any(|configured| {
        configured
            .module
            .strip_prefix("node:")
            .unwrap_or(&configured.module)
            == module
            && configured.export.as_deref().is_none_or(|export| {
                export == export_path
                    || export
                        .strip_prefix(export_path)
                        .is_some_and(|tail| tail.starts_with('.'))
            })
    }) {
        return true;
    }
    if FS_MODULES.contains(&module) {
        return !matches!(export_path, "readFile" | "readFileSync");
    }
    !(GLOB_MODULES.contains(&module) && GLOB_PURE.contains(&export_path))
}
