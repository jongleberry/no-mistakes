//! Installed-package subpath checks for modern TypeScript resolution modes.
use super::installed_package::{exports_have, has_disk_subpath};
use super::package_name;
use crate::source_access::{JsonLoadError, SourceAccess};
use crate::ts_resolver::{
    alternate_node_builtin_specifier, strip_specifier_query_fragment, ImportResolver, TsConfig,
};
use crate::workspace_resolution::TypeScriptResolutionMode::{Bundler, Node16, NodeNext};
use no_mistakes_invocation::RepoPath;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Options controlling how installed-package disk probes match runtime and
/// suffix-bearing files.
#[derive(Clone, Copy, Default)]
pub struct DiskProbeOptions<'a> {
    pub module_suffixes: Option<&'a [String]>,
    pub allow_json: bool,
    pub allow_node: bool,
    /// Node runtime `require` ignores TypeScript's `moduleSuffixes`, so when
    /// `moduleSuffixes` omits `""`, also probe the plain filename.
    pub allow_plain_fallback: bool,
}

pub(super) fn probe_path(file: &Path, importer: &Path, options: DiskProbeOptions<'_>) -> bool {
    let config = TsConfig::default();
    if let Some(file_str) = file.to_str() {
        let with_suffixes = ImportResolver::new(&config).without_cache();
        if with_suffixes
            .clone()
            .with_module_suffix_list(options.module_suffixes.map(Arc::from))
            .resolve(file_str, importer)
            .is_some()
            || (options.allow_plain_fallback
                && options.module_suffixes.is_some()
                && with_suffixes.resolve(file_str, importer).is_some())
        {
            return true;
        }
    }
    has_extra_runtime_extension(file, options)
        || (file.is_dir() && has_extra_runtime_extension(&file.join("index"), options))
}

fn has_extra_runtime_extension(base: &Path, options: DiskProbeOptions<'_>) -> bool {
    let check_ext = |ext: &str| {
        let exists = |suffix: &str| {
            let mut candidate = base.as_os_str().to_os_string();
            candidate.push(suffix);
            candidate.push(ext);
            PathBuf::from(candidate).is_file()
        };
        if let Some(suffixes) = options.module_suffixes {
            suffixes.iter().any(|s| exists(s)) || (options.allow_plain_fallback && exists(""))
        } else {
            exists("")
        }
    };
    (options.allow_json && check_ext(".json")) || (options.allow_node && check_ext(".node"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SubpathState {
    /// Provided or unjudgeable (unreadable manifest, `typesVersions`, unreadable `exports`).
    Provided,
    /// Manifest declares `exports` and no matching target file exists; blocks outer copies.
    BlockedByExports,
    /// No `exports` or `typesVersions`, and no matching file exists on disk here.
    MissingOnDisk,
}

fn package_subpath_state(
    package: &Path,
    subpath: &str,
    importer: &Path,
    options: DiskProbeOptions<'_>,
    sources: &dyn SourceAccess,
) -> SubpathState {
    match sources.parse_json_path(&RepoPath::resolve_os_path(package, "package.json")) {
        Ok(manifest) => {
            if let Some(exports) = manifest.get("exports").filter(|value| !value.is_null()) {
                return if exports_have(package, exports, subpath, options.module_suffixes) {
                    SubpathState::Provided
                } else {
                    SubpathState::BlockedByExports
                };
            }
            if manifest.get("typesVersions").is_some() {
                return SubpathState::Provided;
            }
        }
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => {}
        Err(_) => return SubpathState::Provided,
    }
    if has_disk_subpath(package, subpath, importer, options, sources) {
        SubpathState::Provided
    } else {
        SubpathState::MissingOnDisk
    }
}

fn lookup_subpath(
    folder: impl Fn(&Path) -> PathBuf,
    subpath: &str,
    importer: &Path,
    options: DiskProbeOptions<'_>,
    sources: &dyn SourceAccess,
) -> Option<SubpathState> {
    let mut found = None;
    for dir in importer.ancestors().skip(1) {
        let package = folder(&dir.join("node_modules"));
        if !package.is_dir() {
            continue;
        }
        let state = package_subpath_state(&package, subpath, importer, options, sources);
        if state != SubpathState::MissingOnDisk {
            return Some(state);
        }
        found = Some(state);
    }
    found
}

impl ImportResolver<'_> {
    /// Disk-probe options matching this resolver's mode and `moduleSuffixes`.
    pub fn disk_probe_options(&self, require_load: bool) -> DiskProbeOptions<'_> {
        DiskProbeOptions {
            module_suffixes: self.module_suffixes.as_deref(),
            allow_json: require_load || self.module_resolution == Bundler,
            allow_node: require_load,
            allow_plain_fallback: require_load,
        }
    }

    /// Rejects subpaths missing from installed packages in modern resolution modes.
    /// Runtime imports stop at the nearest package when its `exports` block the subpath;
    /// erased imports also check matching `@types` packages.
    pub fn rejects_installed_subpath(
        &self,
        specifier: &str,
        erased: bool,
        require_load: bool,
        importer: &Path,
        sources: &dyn SourceAccess,
    ) -> bool {
        if !matches!(self.module_resolution, Bundler | Node16 | NodeNext)
            || specifier.starts_with("node:")
            || specifier.starts_with("bun:")
            || alternate_node_builtin_specifier(specifier).is_some()
        {
            return false;
        }
        let Some((name, subpath, types_name)) =
            package_name(strip_specifier_query_fragment(specifier))
                .filter(|(_, path, _)| !path.is_empty())
        else {
            return false;
        };
        let options = self.disk_probe_options(require_load);
        match lookup_subpath(|nm| nm.join(&name), &subpath, importer, options, sources) {
            None | Some(SubpathState::Provided) => false,
            Some(_) if erased && !name.starts_with("@types/") => {
                lookup_subpath(
                    |nm| nm.join("@types").join(&types_name),
                    &subpath,
                    importer,
                    options,
                    sources,
                ) != Some(SubpathState::Provided)
            }
            Some(_) => true,
        }
    }
}
