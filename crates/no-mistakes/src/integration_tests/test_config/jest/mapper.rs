use crate::codebase::ts_resolver::{ImportClassification, ImportResolution, VisiblePathLookup};
use crate::codebase::workspaces::IndexedWorkspaceMap;
use crate::integration_tests::types::ModuleNameMapping;
use anyhow::Result;
use no_mistakes_ts_facts::extract::ImportKind;
use regress::{Match, Regex};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub(crate) struct CompiledModuleNameMapping {
    regex: Regex,
    replacements: Vec<String>,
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
    let mut mapped = Vec::new();
    for entry in entries {
        if let Some(captures) = entry.regex.find(specifier) {
            for template in &entry.replacements {
                mapped.push(replace_js_captures(template, specifier, &captures));
            }
            break;
        }
    }
    mapped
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

    fn resolve_mapped(&self, mapped: &str, importing_file: &Path) -> Option<PathBuf> {
        self.inner.resolve(mapped, importing_file).or_else(|| {
            let candidate = Path::new(mapped);
            let visible = candidate
                .is_absolute()
                .then(|| self.inner.visible_files())??;
            resolve_path_with_extensions(candidate, |path| visible.contains_visible(path))
        })
    }
}

impl ImportResolution for ModuleNameMapperResolver<'_> {
    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        apply_compiled_mapper(&self.mappings, specifier)
            .into_iter()
            .find_map(|mapped| self.resolve_mapped(&mapped, importing_file))
            .or_else(|| self.inner.resolve(specifier, importing_file))
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        let mut candidates = self.inner.resolution_candidates(specifier, importing_file);
        for mapped in apply_compiled_mapper(&self.mappings, specifier) {
            candidates.extend(self.inner.resolution_candidates(&mapped, importing_file));
            let path = Path::new(&mapped);
            if path.is_absolute() {
                candidates.extend(extension_candidates(path));
            }
        }
        candidates
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.inner.visible_files()
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        self.inner
            .classify_import(specifier, importing_file, workspace, visible_files, kind)
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        !apply_compiled_mapper(&self.mappings, specifier).is_empty()
            || self.inner.matches_paths_alias(specifier, importing_file)
    }
}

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
