use super::{Index, Reader, Stmt};
use no_mistakes_core::codebase::{
    lang_frontends::source_text::read_frontend_source, ts_source::SourceStore,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct ScannedFile {
    pub(super) path: PathBuf,
    pub(super) package: String,
    pub(super) prefix: String,
    pub(super) source: Arc<str>,
    pub(super) module: Arc<super::super::ModModule>,
    pub(super) definitions: BTreeMap<String, (PathBuf, String)>,
    pub(super) bases: Vec<String>,
    pub(super) parents: Vec<(String, Vec<String>)>,
    pub(super) globals: super::super::lineage::Bindings,
}

pub(super) fn scan_file(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
) -> Result<ScannedFile, String> {
    let rel = path.strip_prefix(root).unwrap_or(path);
    let source = read_frontend_source(path, sources).map_err(|error| error.to_string())?;
    let module = sources.python_module(path, &source)?;
    let module_path = no_mistakes_invocation::RepoPath::slash_os_display(&rel.with_extension(""));
    let package = module_path
        .rsplit_once('/')
        .map_or("", |(dir, _)| dir)
        .replace('/', ".");
    let prefix = if path.ends_with("__init__.py") {
        package.clone()
    } else {
        module_path.replace('/', ".")
    };
    let empty = Index::default();
    let mut reader = Reader::with_package("", &empty, &package, false);
    let mut definitions = BTreeMap::new();
    let mut bases_out = Vec::new();
    let mut parents = Vec::new();
    // Capture the binding at definition time. Export only names still
    // bound at module exit, even if an earlier class had the same name.
    for stmt in &module.body {
        if let Stmt::ClassDef(class) = stmt {
            let class_key = super::super::lineage::key(class);
            let key = format!("{prefix}.{class_key}");
            let bases: Vec<_> = class
                .bases()
                .iter()
                .map(|base| {
                    if base.is_call_expr() {
                        String::new()
                    } else {
                        reader.name(base)
                    }
                })
                .collect();
            definitions.insert(key.clone(), (path.to_path_buf(), class_key));
            bases_out.extend(bases.iter().cloned());
            parents.push((key.clone(), bases));
            reader.imports.insert(class.name.to_string(), key);
        } else {
            reader.bind_global(stmt);
        }
    }
    let globals = reader.imports;
    Ok(ScannedFile {
        path: path.to_path_buf(),
        package,
        prefix,
        source,
        module,
        definitions,
        bases: bases_out,
        parents,
        globals,
    })
}
