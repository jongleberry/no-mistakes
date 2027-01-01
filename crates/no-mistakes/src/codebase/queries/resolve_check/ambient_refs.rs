//! Triple-slash reference parsing and `types`/`@types` discovery for ambient
//! `declare module` lookup.
use super::packages::resolve_package_type_files;
use super::AmbientWarning;
use crate::codebase::comment_only::{parse_reference_directive, ReferenceDirective};
use crate::codebase::ts_resolver::{
    declarations_package, normalize_path, TsConfigDeclarationScope,
};
use crate::codebase::ts_source::SourceAccess;
use std::path::{Path, PathBuf};

#[path = "ambient_refs_roots.rs"]
mod roots;
use roots::{ancestors_for_lookup, collect_root_type_entries, default_type_roots};

#[derive(Clone)]
pub(super) enum TripleSlashRef {
    Path(String),
    Types(String),
}

pub(super) fn parse_triple_slash_ref(content: &str) -> Option<TripleSlashRef> {
    match parse_reference_directive(content.strip_prefix('/')?)? {
        ReferenceDirective::Path(path) => Some(TripleSlashRef::Path(path)),
        ReferenceDirective::Types(types) => Some(TripleSlashRef::Types(types)),
        ReferenceDirective::Other => None,
    }
}

pub(super) fn resolve_reference_path(from_file: &Path, raw: &str) -> Option<PathBuf> {
    let probe = |dir: &Path| {
        let base = normalize_path(&dir.join(raw));
        if base.is_file() {
            return Some(base);
        }
        for ext in ["ts", "tsx", "d.ts", "mts", "d.mts", "cts", "d.cts"] {
            let mut with_ext = base.clone().into_os_string();
            with_ext.push(".");
            with_ext.push(ext);
            let with_ext = PathBuf::from(with_ext);
            if with_ext.is_file() {
                return Some(with_ext);
            }
        }
        None
    };
    lookup_dirs(from_file, Path::new(""))
        .into_iter()
        .find_map(|dir| probe(&dir))
}

pub(super) fn collect_type_package_entries(
    root: &Path,
    scope: &TsConfigDeclarationScope,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut scan_roots = scope.types().is_none();
    if let Some(names) = scope.types() {
        let config_dir = [scope.config_dir().to_path_buf()];
        for name in names {
            if name == "*" {
                scan_roots = true;
                continue;
            }
            files.extend(resolve_type_name(
                root,
                &config_dir,
                scope.type_roots(),
                name,
                scope.type_roots().is_none(),
                sources,
                warnings,
            ));
        }
    }
    if scan_roots {
        collect_root_type_entries(root, scope, sources, warnings, &mut files);
    }
    files
}

pub(super) fn resolve_reference_types(
    root: &Path,
    from_file: &Path,
    scope: &TsConfigDeclarationScope,
    raw: &str,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
) -> Vec<PathBuf> {
    let dirs = lookup_dirs(from_file, scope.config_dir());
    resolve_type_name(
        root,
        &dirs,
        scope.type_roots(),
        raw,
        true,
        sources,
        warnings,
    )
}

fn lookup_dirs(from_file: &Path, fallback: &Path) -> Vec<PathBuf> {
    let lexical = from_file.parent().unwrap_or(fallback);
    let mut dirs = Vec::new();
    if let Some(real) = std::fs::canonicalize(from_file)
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
    {
        dirs.push(real);
    }
    let lexical = normalize_path(lexical);
    if !dirs.iter().any(|dir| dir == &lexical) {
        dirs.push(lexical);
    }
    dirs
}

fn resolve_type_name(
    root: &Path,
    start_dirs: &[PathBuf],
    type_roots: Option<&[PathBuf]>,
    raw: &str,
    check_node_modules: bool,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
) -> Vec<PathBuf> {
    if raw.starts_with("./") || raw.starts_with("../") || Path::new(raw).is_absolute() {
        return start_dirs
            .iter()
            .find_map(|dir| resolve_reference_path(&dir.join("__ref__.ts"), raw))
            .into_iter()
            .collect();
    }
    let Some((pkg_name, subpath, types_name)) = declarations_package::package_name(raw) else {
        return Vec::new();
    };
    let try_pkg = |pkg_dir: PathBuf, warnings: &mut Vec<AmbientWarning>| {
        if !pkg_dir.is_dir() {
            return None;
        }
        let before = warnings.len();
        let found = resolve_package_type_files(root, &pkg_dir, &subpath, sources, warnings);
        (!found.is_empty() || warnings.len() > before).then_some(found)
    };
    let roots = type_roots.map(|r| r.to_vec()).unwrap_or_else(|| {
        start_dirs
            .iter()
            .flat_map(|d| default_type_roots(d, root))
            .collect()
    });
    for type_root in roots {
        if let Some(found) = try_pkg(type_root.join(&types_name), warnings) {
            return found;
        }
    }
    if !check_node_modules {
        return Vec::new();
    }
    for start_dir in start_dirs {
        for ancestor in ancestors_for_lookup(start_dir, root) {
            let nm = ancestor.join("node_modules");
            for pkg_dir in [nm.join(&pkg_name), nm.join("@types").join(&types_name)] {
                if let Some(found) = try_pkg(pkg_dir, warnings) {
                    return found;
                }
            }
        }
    }
    Vec::new()
}
