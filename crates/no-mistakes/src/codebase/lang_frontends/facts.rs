use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LangFileFacts {
    pub path: PathBuf,
    pub go_types: Option<Box<super::go_interfaces::Types>>,
    pub go_names: Option<Box<SubjectSymbols>>,
    pub package: Option<String>,
    pub module: Option<String>,
    pub imports: Vec<String>,
    pub resolved_imports: Vec<PathBuf>,
    /// Files found by following a used name to its declaration, without those
    /// in `resolved_imports`. Written module paths can lead to some of them too.
    pub named_imports: Vec<PathBuf>,
    pub path_modules: Vec<String>,
    pub declarations: Vec<String>,
    pub declaration_lines: Vec<u32>,
    pub declaration_kinds: Vec<&'static str>,
    pub capture_lines: BTreeMap<String, u32>,
    pub re_exports: Vec<super::declaration_lines::ReExportAlias>,
    pub references: Vec<String>,
    pub route_handlers: Vec<(String, String)>,
    pub routes: Vec<super::http_evidence::NativeRouteFact>,
    pub http_calls: Vec<String>,
    pub http_call_facts: Vec<super::http_evidence::NativeHttpCallFact>,
    pub queue_enqueues: Vec<String>,
    pub queue_workers: Vec<String>,
    pub mods: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SubjectSymbols {
    pub namespace: String,
    pub declarations: BTreeSet<String>,
    pub references: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct KotlinSymbols {
    pub namespace: String,
    pub imports: BTreeMap<String, (String, String)>,
    pub star_imports: BTreeSet<String>,
    pub functions: BTreeSet<String>,
    pub calls: BTreeSet<String>,
    pub type_references: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LangFactMap {
    pub pytest: BTreeMap<PathBuf, BTreeSet<PathBuf>>, // Test, helper or `conftest.py` to the files of its fixtures.
    pub files: BTreeMap<PathBuf, LangFileFacts>,
    pub declarations: HashMap<String, BTreeSet<PathBuf>>,
    pub files_by_module: HashMap<String, BTreeSet<PathBuf>>,
    pub files_by_package: HashMap<String, BTreeSet<PathBuf>>,
    pub package_roots: BTreeMap<String, PathBuf>,
    pub package_path_deps: BTreeSet<(String, String)>,
    /// Files handed to the per-file extractor, including reads that yielded no facts.
    pub scanned_files: usize,
    /// Configured files the extractor skipped because the source could not be read.
    pub unread_files: BTreeSet<PathBuf>,
}

impl LangFactMap {
    pub(crate) fn index_file(&mut self, file: LangFileFacts) {
        if let Some(package) = &file.package {
            self.files_by_package
                .entry(package.clone())
                .or_default()
                .insert(file.path.clone());
        }
        if let Some(module) = &file.module {
            let name = file.path.file_name().and_then(|name| name.to_str());
            if !name.is_some_and(|name| name.ends_with("_test.go")) {
                self.files_by_module
                    .entry(module.clone())
                    .or_default()
                    .insert(file.path.clone());
            }
        }
        for declaration in &file.declarations {
            self.declarations
                .entry(declaration.clone())
                .or_default()
                .insert(file.path.clone());
            if file.path.extension().and_then(|ext| ext.to_str()) == Some("php") {
                self.files_by_module
                    .entry(declaration.clone())
                    .or_default()
                    .insert(file.path.clone());
            }
        }
        self.files.insert(file.path.clone(), file);
    }
}

pub(crate) fn configured_roots(root: &Path, entries: &[String]) -> Vec<PathBuf> {
    entries
        .iter()
        .map(|entry| {
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(entry.trim_end_matches('/')),
            ))
        })
        .collect()
}

pub(crate) fn index_parsed_files(mut files: Vec<LangFileFacts>) -> LangFactMap {
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let mut facts = LangFactMap::default();
    for file in files {
        facts.index_file(file);
    }
    facts
}

pub(crate) fn collect_files_parallel<F>(files: Vec<PathBuf>, parse: F) -> LangFactMap
where
    F: Fn(&Path) -> Option<LangFileFacts> + Sync,
{
    let scanned_files = files.len();
    use rayon::prelude::*;
    let parsed: Vec<(PathBuf, Option<LangFileFacts>)> = files
        .par_iter()
        .map(|path| (path.clone(), parse(path)))
        .collect();
    let mut unread_files = BTreeSet::new();
    let mut parsed_files = Vec::new();
    for (path, file) in parsed {
        if let Some(file) = file {
            parsed_files.push(file);
        } else {
            unread_files.insert(path);
        }
    }
    let mut facts = index_parsed_files(parsed_files);
    facts.scanned_files = scanned_files;
    facts.unread_files = unread_files;
    facts
}

pub(crate) fn files_under(
    all_files: &[PathBuf],
    roots: &[PathBuf],
    extension: &str,
) -> Vec<PathBuf> {
    if roots.is_empty() {
        return Vec::new();
    }
    all_files
        .iter()
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some(extension))
        .filter(|path| roots.iter().any(|root| path.starts_with(root)))
        .cloned()
        .collect()
}

pub(crate) fn module_from_path(package_root: &Path, path: &Path) -> Option<String> {
    module_from_path_inner(package_root, path, false)
}

pub(crate) fn rust_module_from_path(package_root: &Path, path: &Path) -> Option<String> {
    module_from_path_inner(package_root, path, true)
}

fn module_from_path_inner(package_root: &Path, path: &Path, rust: bool) -> Option<String> {
    let rel = path.strip_prefix(package_root).ok()?;
    let mut parts: Vec<String> = rel
        .iter()
        .map(|part| no_mistakes_invocation::RepoPath::slash_os_display(Path::new(part)))
        .collect();
    if let Some(last) = parts.last_mut() {
        if let Some((stem, _)) = last.rsplit_once('.') {
            *last = stem.to_string();
        }
    }
    if parts
        .last()
        .is_some_and(|p| p == "__init__" || (rust && p == "mod"))
    {
        parts.pop();
    }
    if parts.is_empty() || (rust && parts.len() == 1 && matches!(parts[0].as_str(), "lib" | "main"))
    {
        return None;
    }
    Some(parts.join("."))
}

pub(crate) fn owning_package<'a>(
    path: &'a Path,
    roots: &'a [PathBuf],
    names: &'a [String],
) -> Option<String> {
    roots
        .iter()
        .zip(names.iter())
        .filter(|(root, _)| path.starts_with(root))
        .max_by_key(|(root, _)| root.components().count())
        .map(|(_, name)| name.trim_end_matches('/').to_string())
}
