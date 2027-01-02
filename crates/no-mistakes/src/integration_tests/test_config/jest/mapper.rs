use crate::codebase::ts_resolver::{ImportClassification, ImportResolution, VisiblePathLookup};
use crate::codebase::workspaces::IndexedWorkspaceMap;
use crate::integration_tests::types::ModuleNameMapping;
use anyhow::Result;
use no_mistakes_ts_facts::extract::ImportKind;
use regress::{Match, Regex};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone)]
#[doc(hidden)]
pub struct CompiledModuleNameMapping {
    regex: Regex,
    replacements: Vec<String>,
    require_from: Option<PathBuf>,
}

pub(crate) fn compile_mapper(
    entries: &[ModuleNameMapping],
) -> Result<Vec<CompiledModuleNameMapping>> {
    entries
        .iter()
        .map(|entry| {
            let regex = Regex::new(&entry.pattern).map_err(|error| {
                anyhow::anyhow!(
                    "invalid Jest moduleNameMapper pattern `{}`: {error}",
                    entry.pattern
                )
            })?;
            Ok(CompiledModuleNameMapping {
                regex,
                replacements: entry.replacements.clone(),
                require_from: entry.require_from.clone(),
            })
        })
        .collect()
}

pub(crate) fn expand_root_dir_in_value(value: &str, root_dir: &Path) -> String {
    let slash = slash_path(root_dir);
    value.replace("<rootDir>", &slash)
}

pub(crate) fn slash_path(path: &Path) -> String {
    let normalized = crate::codebase::ts_resolver::normalize_path(path);
    no_mistakes_invocation::RepoPath::slash_os_display(&normalized)
}

pub(crate) fn apply_compiled_mapper(
    entries: &[CompiledModuleNameMapping],
    specifier: &str,
) -> Vec<String> {
    apply_compiled_mapper_with_origin(entries, specifier)
        .into_iter()
        .map(|(mapped, _)| mapped)
        .collect()
}

pub(crate) fn apply_compiled_mapper_with_origin<'a>(
    entries: &'a [CompiledModuleNameMapping],
    specifier: &str,
) -> Vec<(String, Option<&'a Path>)> {
    let Some((index, captures)) = first_mapping(entries, specifier) else {
        return Vec::new();
    };
    let entry = &entries[index];
    let origin = entry.require_from.as_deref();
    entry
        .replacements
        .iter()
        .map(|template| (replace_js_captures(template, specifier, &captures), origin))
        .collect()
}

// Binding variants preserve the declaration order, including entries with
// no local replacements. The index identifies a mapping within its project.
fn first_mapping(entries: &[CompiledModuleNameMapping], specifier: &str) -> Option<(usize, Match)> {
    entries.iter().enumerate().find_map(|(index, entry)| {
        entry
            .regex
            .find(specifier)
            .map(|captures| (index, captures))
    })
}

fn replace_js_captures(template: &str, specifier: &str, captures: &Match) -> String {
    let bytes = template.as_bytes();
    let mut out = String::with_capacity(template.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'$' && index + 1 < bytes.len() {
            match bytes[index + 1] {
                b'$' => {
                    out.push('$');
                    index += 2;
                    continue;
                }
                b'0'..=b'9' => {
                    let start = index + 1;
                    let mut end = start;
                    while end < bytes.len() && bytes[end].is_ascii_digit() {
                        end += 1;
                    }
                    if let Ok(group) = template[start..end].parse::<usize>() {
                        if let Some(matched) = captures.group(group) {
                            out.push_str(&specifier[matched]);
                        }
                    }
                    index = end;
                    continue;
                }
                _ => {}
            }
        }
        let ch = template[index..].chars().next().unwrap();
        out.push(ch);
        index += ch.len_utf8();
    }
    out
}

pub(crate) struct ModuleNameMapperResolver<'a> {
    inner: &'a dyn ImportResolution,
    mappings: Vec<CompiledModuleNameMapping>,
}

impl<'a> ModuleNameMapperResolver<'a> {
    pub(crate) fn new(
        inner: &'a dyn ImportResolution,
        entries: &[ModuleNameMapping],
    ) -> Result<Self> {
        Ok(Self {
            inner,
            mappings: compile_mapper(entries)?,
        })
    }

    fn resolve_mapped(
        &self,
        mapped: &str,
        importing_file: &Path,
        kind: ImportKind,
    ) -> Option<PathBuf> {
        self.inner
            .resolve_for_load(mapped, importing_file, kind)
            .or_else(|| {
                let candidate = Path::new(mapped);
                let visible = candidate
                    .is_absolute()
                    .then(|| self.inner.visible_files())??;
                resolve_path_with_extensions(candidate, |path| visible.contains_visible(path))
            })
    }
}

include!("mapper/resolver.rs");
include!("mapper/bound.rs");

const TS_JS_EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs", "json"];

pub(crate) fn resolve_path_with_extensions(
    base: &Path,
    mut exists: impl FnMut(&Path) -> bool,
) -> Option<PathBuf> {
    let normalized = crate::codebase::ts_resolver::normalize_path(base);
    if exists(&normalized) {
        return Some(normalized);
    }
    extension_candidates(&normalized)
        .into_iter()
        .find(|candidate| exists(candidate))
}

fn extension_candidates(base: &Path) -> Vec<PathBuf> {
    let normalized = crate::codebase::ts_resolver::normalize_path(base);
    let mut out = Vec::with_capacity(TS_JS_EXTENSIONS.len() * 2 + 1);
    out.push(normalized.clone());
    if let Some(stem) = normalized.file_name() {
        for ext in TS_JS_EXTENSIONS {
            let mut file_name = stem.to_os_string();
            file_name.push(".");
            file_name.push(ext);
            out.push(normalized.with_file_name(file_name));
        }
    }
    out.extend(
        TS_JS_EXTENSIONS
            .iter()
            .map(|ext| normalized.join(format!("index.{ext}"))),
    );
    out
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mapper/tests.rs"]
mod tests;
