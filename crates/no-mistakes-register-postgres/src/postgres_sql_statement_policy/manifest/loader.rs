use super::derive_support::{evaluate, ConstInit};
use super::facts::{Export, Facts};
use super::Scope;
use anyhow::{anyhow, Result};
use no_mistakes_core::ast::with_program;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_ts_facts::derived_arrays::{Val, Vals};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub(super) struct Loader<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    resolver: Scope<'a>,
    option: &'a str,
    files: HashMap<PathBuf, Rc<Facts>>,
    done: HashMap<(PathBuf, String), Vec<Val>>,
    done_objects: HashMap<(PathBuf, String), Vec<String>>,
    stack: Vec<(PathBuf, String)>,
    pub(super) top: Option<(String, String)>,
}

impl<'a> Loader<'a> {
    pub(super) fn new(
        root: &'a Path,
        sources: &'a SourceStore,
        resolver: Scope<'a>,
        option: &'a str,
    ) -> Self {
        Self {
            root,
            sources,
            resolver,
            option,
            files: HashMap::new(),
            done: HashMap::new(),
            done_objects: HashMap::new(),
            stack: Vec::new(),
            top: None,
        }
    }

    fn fail(&self, binding: &str, file: &str, reason: &str) -> anyhow::Error {
        self.fail_kind(binding, file, "array of string literals", reason)
    }

    fn fail_kind(&self, binding: &str, file: &str, kind: &str, reason: &str) -> anyhow::Error {
        let mut message = format!(
            "{}: binding {binding} in {file} is not a static {kind}",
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
        let facts = with_program(path, source.as_ref(), |program, _| {
            super::facts::extract(program)
        })
        .map_err(|_| anyhow!("{option}: failed to parse {file}"))?;
        let facts = Rc::new(facts);
        self.files.insert(path.to_path_buf(), Rc::clone(&facts));
        Ok(facts)
    }

    /// Ids of the const that `file` exports as `binding`.
    pub(super) fn exported_ids(
        &mut self,
        path: &Path,
        file: &str,
        binding: &str,
    ) -> Result<Vec<String>> {
        let values = self.exported_values(path, file, binding)?;
        self.strings(values, binding, file)
    }

    fn exported_values(&mut self, path: &Path, file: &str, binding: &str) -> Result<Vec<Val>> {
        let facts = self.facts(path, file)?;
        match facts.exports.get(binding) {
            Some(Export::Local(local)) => self.local_values(path, file, local),
            Some(Export::Reexport) => Err(self.fail(
                binding,
                file,
                "a re-export is not followed; point at the module that declares the array",
            )),
            None => Err(self.fail(binding, file, "")),
        }
    }

    fn strings(&self, values: Vec<Val>, binding: &str, file: &str) -> Result<Vec<String>> {
        values
            .into_iter()
            .map(|value| match value {
                Val::Str(id) => Ok(id),
                _ => Err(self.fail(
                    binding,
                    file,
                    "every element must be a string literal or a spread of a binding",
                )),
            })
            .collect()
    }

    fn local_values(&mut self, path: &Path, file: &str, name: &str) -> Result<Vec<Val>> {
        let key = (path.to_path_buf(), name.to_string());
        if let Some(values) = self.done.get(&key) {
            return Ok(values.clone());
        }
        if self.stack.contains(&key) {
            return Err(self.fail(name, file, "it spreads itself through a cycle of bindings"));
        }
        let facts = self.facts(path, file)?;
        if facts.mutated.contains(name) {
            return Err(self.fail(name, file, "it is changed after its declaration"));
        }
        let init = match facts.consts.get(name) {
            Some(init) => init.clone(),
            None => return Err(self.fail(name, file, "it is not a const declared in this file")),
        };
        self.stack.push(key.clone());
        let result = (|| -> Result<Vec<Val>> {
            match init {
                ConstInit::Items(items) => self.resolve_items(path, file, name, &facts, items),
                ConstInit::ObjectValuesFlat(call) => {
                    self.object_values_flat(path, file, name, &facts, call)
                }
                ConstInit::Alias(target) => {
                    self.alias_array_values(path, file, name, &facts, &target)
                }
                ConstInit::Derived { span, dependencies } => {
                    let mut vals = Vals::default();
                    for dep in dependencies {
                        vals.insert(
                            dep.clone(),
                            self.spread_values(path, file, name, &facts, &dep)?,
                        );
                    }
                    let source = self
                        .sources
                        .read_source_path(path)
                        .map_err(|_| anyhow!("{}: cannot read {file}", self.option))?;
                    evaluate(path, source.as_ref(), name, span, &vals).map_err(|why| {
                        let reason = if why.contains("callback `") {
                            why
                        } else {
                            "every element must be a string literal or a spread of a binding".into()
                        };
                        self.fail(name, file, &reason)
                    })
                }
                ConstInit::Object(_) | ConstInit::Invalid => Err(self.fail(
                    name,
                    file,
                    "every element must be a string literal or a spread of a binding",
                )),
            }
        })();
        self.stack.pop();
        let values = result?;
        self.done.insert(key, values.clone());
        Ok(values)
    }
}

mod object_values;
mod spread;
