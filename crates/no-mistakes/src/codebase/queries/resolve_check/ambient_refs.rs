//! Triple-slash reference parsing and `types`/`@types` discovery for ambient
//! `declare module` lookup.
use super::packages::{
    bounded_ancestors, default_type_roots, resolve_package_type_files, split_package_and_subpath,
};
use super::{make_warning, AmbientWarning};
use crate::codebase::ts_resolver::{normalize_path, TsConfigDeclarationScope};
use crate::codebase::ts_source::SourceAccess;
use crate::fx::FxHashSet;
use ignore::WalkBuilder;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) enum TripleSlashRef {
    Path(String),
    Types(String),
}

pub(super) fn parse_triple_slash_ref(content: &str) -> Option<TripleSlashRef> {
    let tag = content.strip_prefix('/').map(str::trim_start)?;
    if !tag.starts_with("<reference") {
        return None;
    }
    let mut reader = quick_xml::Reader::from_str(tag);
    if !matches!(reader.read_event(), Ok(quick_xml::events::Event::Empty(_))) {
        return None;
    }
    let reference = &tag[..reader.buffer_position() as usize];
    let doc = roxmltree::Document::parse(reference).ok()?;
    let element = doc.root_element();
    if !element.has_tag_name("reference") {
        return None;
    }
    if let Some(path) = element.attribute("path").filter(|v| !v.is_empty()) {
        return Some(TripleSlashRef::Path(path.to_owned()));
    }
    element
        .attribute("types")
        .filter(|v| !v.is_empty())
        .map(|types| TripleSlashRef::Types(types.to_owned()))
}

pub(super) fn resolve_reference_path(from_file: &Path, raw: &str) -> Option<PathBuf> {
    let candidate = Path::new(raw);
    let base = if candidate.is_absolute() {
        normalize_path(candidate)
    } else {
        normalize_path(&from_file.parent()?.join(candidate))
    };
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
}

pub(super) fn collect_type_package_entries(
    root: &Path,
    scope: &TsConfigDeclarationScope,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
) -> Vec<PathBuf> {
    if let Some((names, names_dir)) = scope.types() {
        let mut files = Vec::new();
        for name in names {
            files.extend(resolve_type_name(
                root,
                names_dir,
                scope.type_roots(),
                name,
                scope.type_roots().is_none(),
                sources,
                warnings,
            ));
        }
        return files;
    }
    let type_roots = scope
        .type_roots()
        .map(|roots| roots.to_vec())
        .unwrap_or_else(|| default_type_roots(scope.config_dir(), root));
    let mut seen: FxHashSet<OsString> = FxHashSet::default();
    let mut files = Vec::new();
    for type_root in type_roots {
        match std::fs::symlink_metadata(&type_root) {
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => {
                warnings.push(make_warning(
                    root,
                    &type_root,
                    &format!("cannot read {error}"),
                ));
                continue;
            }
            Ok(meta) if !meta.is_dir() => continue,
            Ok(_) => {}
        }
        let walker = WalkBuilder::new(&type_root)
            .max_depth(Some(1))
            .standard_filters(false)
            .build();
        for entry in walker {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    warnings.push(make_warning(
                        root,
                        &type_root,
                        &format!("cannot walk {error}"),
                    ));
                    continue;
                }
            };
            if entry.depth() == 0 || !entry.file_type().is_some_and(|ft| ft.is_dir()) {
                continue;
            }
            let name = entry.file_name().to_os_string();
            if name.as_encoded_bytes().starts_with(b".") || !seen.insert(name) {
                continue;
            }
            files.extend(resolve_package_type_files(
                root,
                entry.path(),
                "",
                sources,
                warnings,
            ));
        }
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
    let start_dir = from_file.parent().unwrap_or(scope.config_dir());
    resolve_type_name(
        root,
        start_dir,
        scope.type_roots(),
        raw,
        true,
        sources,
        warnings,
    )
}

fn resolve_type_name(
    root: &Path,
    start_dir: &Path,
    type_roots: Option<&[PathBuf]>,
    raw: &str,
    check_node_modules: bool,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
) -> Vec<PathBuf> {
    if raw.starts_with("./") || raw.starts_with("../") || Path::new(raw).is_absolute() {
        return resolve_reference_path(&start_dir.join("__ref__.ts"), raw)
            .into_iter()
            .collect();
    }
    let (pkg_name, subpath, types_name) = split_package_and_subpath(raw);
    let roots = type_roots
        .map(|roots| roots.to_vec())
        .unwrap_or_else(|| default_type_roots(start_dir, root));
    for type_root in roots {
        let pkg_dir = type_root.join(&types_name);
        if pkg_dir.is_dir() {
            return resolve_package_type_files(root, &pkg_dir, &subpath, sources, warnings);
        }
    }
    if !check_node_modules {
        return Vec::new();
    }
    for ancestor in bounded_ancestors(start_dir, root) {
        let pkg_dir = ancestor.join("node_modules").join(&pkg_name);
        if pkg_dir.is_dir() {
            return resolve_package_type_files(root, &pkg_dir, &subpath, sources, warnings);
        }
    }
    Vec::new()
}
