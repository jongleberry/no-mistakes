use crate::ast::with_program;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::{ImportResolver, TsConfig};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::{anyhow, bail, Result};
use facts::{Export, Facts, Item};
use no_mistakes_postgres_rules::sql_statement_policy::{plan_evidence::ManifestExport, RULE_ID};
use crate::fx::PathSet;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

mod facts;
mod mutation;

/// The request's file universe and session, borrowed for relative-import resolution.
pub(super) struct Scope<'a> {
    pub files: &'a [PathBuf],
    pub session: Option<&'a AnalysisSession>,
}

pub(super) fn allowed_ids(
    root: &Path,
    sources: &SourceStore,
    scope: &Scope<'_>,
    manifests: &[ManifestExport],
) -> Result<BTreeSet<String>> {
    let option = format!("{RULE_ID} option planEvidence.scenarioManifests");
    let mut loader = Loader::new(root, sources, scope, &option);
    let mut allowed = BTreeSet::new();
    for export in manifests {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, export.file());
        let (file, binding) = (export.file(), export.binding());
        loader.top = Some((binding.to_string(), file.to_string()));
        let ids = loader.exported_ids(&path, file, binding)?;
        for id in ids {
            if !valid_scenario_id(&id) {
                bail!("{option}: invalid scenario id `{id}` in binding {binding} in {file}");
            }
            allowed.insert(id);
        }
    }
    Ok(allowed)
}

struct Loader<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    resolver: ImportResolver<'static>,
    option: &'a str,
    files: HashMap<PathBuf, Rc<Facts>>,
    done: HashMap<(PathBuf, String), Vec<String>>,
    stack: Vec<(PathBuf, String)>,
    top: Option<(String, String)>,
}

impl<'a> Loader<'a> {
    fn new(root: &'a Path, sources: &'a SourceStore, scope: &Scope<'_>, option: &'a str) -> Self {
        let visible = Arc::new(PathSet::from_iter(scope.files.iter().cloned()));
        let config = Arc::new(TsConfig::default());
        let resolver = match scope.session {
            Some(session) => ImportResolver::new_owned_in_session(config, visible, session),
            None => ImportResolver::new_owned(config).with_owned_visible(visible),
        };
        Self {
            root,
            sources,
            resolver,
            option,
            files: HashMap::new(),
            done: HashMap::new(),
            stack: Vec::new(),
            top: None,
        }
    }

    fn fail(&self, binding: &str, file: &str, reason: &str) -> anyhow::Error {
        let mut message = format!(
            "{}: binding {binding} in {file} is not a static array of string literals",
            self.option
        );
        if !reason.is_empty() {
            message.push_str(&format!(": {reason}"));
        }
        match &self.top {
            Some((top, top_file)) if (top.as_str(), top_file.as_str()) != (binding, file) => {
                message.push_str(&format!(" (reached from binding {top} in {top_file})"));
            }
            _ => {}
        }
        anyhow!(message)
    }

    fn facts(&mut self, path: &Path, file: &str) -> Result<Rc<Facts>> {
        if let Some(facts) = self.files.get(path) {
            return Ok(Rc::clone(facts));
        }
        let option = self.option;
        let source = self
            .sources
            .read_source_path(path)
            .map_err(|_| anyhow!("{option}: cannot read {file}"))?;
        let facts = with_program(path, source.as_ref(), |program, _| facts::extract(program))
            .map_err(|_| anyhow!("{option}: failed to parse {file}"))?;
        let facts = Rc::new(facts);
        self.files.insert(path.to_path_buf(), Rc::clone(&facts));
        Ok(facts)
    }

    /// Ids of the const that `file` exports as `binding`.
    fn exported_ids(&mut self, path: &Path, file: &str, binding: &str) -> Result<Vec<String>> {
        let facts = self.facts(path, file)?;
        match facts.exports.get(binding) {
            Some(Export::Local(local)) => self.local_ids(path, file, local),
            Some(Export::Reexport) => Err(self.fail(
                binding,
                file,
                "a re-export is not followed; point at the module that declares the array",
            )),
            None => Err(self.fail(binding, file, "")),
        }
    }

    fn local_ids(&mut self, path: &Path, file: &str, name: &str) -> Result<Vec<String>> {
        let key = (path.to_path_buf(), name.to_string());
        if let Some(ids) = self.done.get(&key) {
            return Ok(ids.clone());
        }
        if self.stack.contains(&key) {
            return Err(self.fail(name, file, "it spreads itself through a cycle of bindings"));
        }
        let facts = self.facts(path, file)?;
        if facts.mutated.contains(name) {
            return Err(self.fail(name, file, "it is changed after its declaration"));
        }
        let items = match facts.consts.get(name) {
            Some(Some(items)) => items,
            Some(None) => {
                let reason = "every element must be a string literal or a spread of a binding";
                return Err(self.fail(name, file, reason));
            }
            None => return Err(self.fail(name, file, "it is not a const declared in this file")),
        };
        self.stack.push(key.clone());
        let mut ids = Vec::new();
        for item in items {
            match item {
                Item::Literal(id) => ids.push(id.clone()),
                Item::Spread(target) => {
                    let spread = self.spread_ids(path, file, name, &facts, target);
                    match spread {
                        Ok(more) => ids.extend(more),
                        Err(error) => {
                            self.stack.pop();
                            return Err(error);
                        }
                    }
                }
            }
        }
        self.stack.pop();
        self.done.insert(key, ids.clone());
        Ok(ids)
    }

    fn spread_ids(
        &mut self,
        path: &Path,
        file: &str,
        owner: &str,
        facts: &Facts,
        target: &str,
    ) -> Result<Vec<String>> {
        if facts.consts.contains_key(target) {
            return self.local_ids(path, file, target);
        }
        let Some((specifier, imported)) = facts.imports.get(target) else {
            let reason = format!("it spreads `{target}`, which is not a const or an import");
            return Err(self.fail(owner, file, &reason));
        };
        if facts.mutated.contains(target) {
            return Err(self.fail(target, file, "it is changed after its declaration"));
        }
        if !specifier.starts_with('.') {
            let reason = format!(
                "it spreads `{target}` from `{specifier}`; only relative imports are followed"
            );
            return Err(self.fail(owner, file, &reason));
        }
        let resolved = self.resolver.resolve(specifier, path);
        let Some(resolved) = resolved else {
            let reason = format!("it spreads `{target}` from `{specifier}`, which does not resolve");
            return Err(self.fail(owner, file, &reason));
        };
        let display = relative_slash_path(self.root, &resolved);
        self.exported_ids(&resolved, &display, imported)
    }
}

fn valid_scenario_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}
