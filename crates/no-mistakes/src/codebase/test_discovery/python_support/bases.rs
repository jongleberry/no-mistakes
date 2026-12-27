//! Prove that a project base supplies no runnable methods. Missing or
//! ambiguous providers keep the test in the plan.
use super::cases::{helper_statement, Cases};
use super::{is_test_name, read_frontend_source, SourceStore, Stmt};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Default)]
pub(in super::super) struct Bases {
    modules: OnceLock<BTreeMap<String, Vec<PathBuf>>>,
}

impl Bases {
    fn provider(
        &self,
        sources: &SourceStore,
        path: &Path,
        level: u32,
        module: &str,
    ) -> Option<PathBuf> {
        let modules = self.modules.get_or_init(|| {
            let mut modules = BTreeMap::<String, Vec<PathBuf>>::new();
            for path in sources.inventory().as_paths() {
                if path.extension().is_some_and(|ext| ext == "py") {
                    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                    modules
                        .entry(stem.into_owned())
                        .or_default()
                        .push(path.clone());
                }
            }
            modules
        });
        let suffix = PathBuf::from_iter(module.split('.')).with_extension("py");
        let candidates = modules.get(module.rsplit('.').next()?)?;
        let mut matching = candidates.iter().filter(|candidate| {
            if level == 0 {
                candidate.ends_with(&suffix)
            } else {
                path.ancestors()
                    .nth(level as usize)
                    .is_some_and(|dir| dir.join(&suffix) == **candidate)
            }
        });
        let first = matching.next()?;
        matching.next().is_none().then(|| first.clone())
    }

    pub(in super::super) fn may_supply(
        &self,
        sources: &SourceStore,
        path: &Path,
        level: u32,
        name: &str,
        local: &dyn Fn(&str) -> bool,
    ) -> bool {
        let mut pending = vec![(path.to_owned(), level, name.to_owned())];
        let mut seen = BTreeSet::new();
        while let Some((source, level, qualified)) = pending.pop() {
            let Some((module, name)) = qualified.rsplit_once('.') else {
                return true;
            };
            let Some(provider) = self.provider(sources, &source, level, module) else {
                return true;
            };
            if !seen.insert((provider.clone(), name.to_owned())) {
                continue;
            }
            let Ok(text) = read_frontend_source(&provider, sources) else {
                return true;
            };
            let Ok(tree) = sources.python_module(&provider, &text) else {
                return true;
            };
            let mut cases = Cases::default();
            let mut found = false;
            for stmt in &tree.body {
                cases.import(stmt, local);
                let Stmt::ClassDef(class) = stmt else {
                    continue;
                };
                if class.name.as_str() != name {
                    continue;
                }
                if found
                    || !class.decorator_list.is_empty()
                    || !class.keywords().is_empty()
                    || class.body.iter().any(|stmt| {
                        !helper_statement(stmt)
                            || matches!(stmt, Stmt::FunctionDef(f) if is_test_name(f.name.as_str()))
                    })
                {
                    return true;
                }
                found = true;
                for base in class.bases() {
                    if cases.standard(base) {
                        continue;
                    }
                    let Some((level, name)) = cases.project_base(base) else {
                        return true;
                    };
                    pending.push((provider.clone(), level, name));
                }
            }
            if !found {
                return true;
            }
        }
        false
    }
}
