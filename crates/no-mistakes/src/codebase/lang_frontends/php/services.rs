//! Symfony loads the base container and then the environment-specific file.
//! Retain both registrations for recall, without evaluating the container.
use super::super::source_text::SERVICE_ANALYSIS;
use super::{LangFactMap, SourceLanguage, SourceStore};
use crate::codebase::ts_resolver::normalize_path;
use anyhow::{ensure, Context, Result};
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::source_access::reread_source;
use serde_yaml::{Mapping, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod resource;

#[derive(Default)]
struct Services {
    names: BTreeSet<String>,
    imports: Vec<PathBuf>,
    classes: Vec<PathBuf>,
}

pub(super) fn link(facts: &mut LangFactMap, roots: &[PathBuf], sources: &SourceStore) {
    let mut pending = Vec::new();
    for root in roots {
        for name in [
            "services.yaml",
            "services.yml",
            "services_test.yaml",
            "services_test.yml",
        ] {
            let path = RepoPath::resolve_os_path(root, &format!("config/{name}"));
            if facts.files.contains_key(&path) {
                pending.push(path);
            }
        }
    }
    let mut seen = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        // The route pass already populated the shared source store.
        let Some(source) = reread_source(sources, &path) else {
            continue;
        };
        let mut services = Services::default();
        if let Err(error) = services.parse(&path, &source, facts) {
            let error = std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("{SERVICE_ANALYSIS}{error:#}"),
            );
            sources.record_unread_source(&path, SourceLanguage::Php, &error);
            facts.unread_files.insert(path.clone());
        }
        pending.extend(services.imports.iter().cloned());
        let file = facts.files.get_mut(&path).expect("queued inventory file");
        file.resolved_imports.extend(services.imports);
        file.resolved_imports.extend(services.classes);
        file.php_names
            .get_or_insert_with(Default::default)
            .php_imports = services.names;
    }
}

impl Services {
    fn parse(&mut self, path: &Path, source: &str, facts: &LangFactMap) -> Result<()> {
        let mut doc: Value = serde_yaml::from_str(source)?;
        doc.apply_merge()?;
        if doc.is_null() {
            return Ok(());
        }
        let top = doc.as_mapping().context("expected a YAML mapping")?;
        let dir = path.parent().context("missing config directory")?;
        let base = self.block(top, dir, facts);
        if let Some(test) = present(top.get("when@test")) {
            self.block(test.as_mapping().context("invalid when@test")?, dir, facts)?;
        }
        base
    }

    fn block(&mut self, block: &Mapping, dir: &Path, facts: &LangFactMap) -> Result<()> {
        let mut result = self.imports(block, dir, facts);
        if let Some(entries) = present(block.get("services")) {
            for (key, value) in entries.as_mapping().context("expected services mapping")? {
                let entry = key
                    .as_str()
                    .context("expected string service id")
                    .and_then(|id| {
                        self.entry(id, value, dir, facts)
                            .with_context(|| format!("service {id}"))
                    });
                result = result.and(entry);
            }
        }
        result
    }

    fn imports(&mut self, block: &Mapping, dir: &Path, facts: &LangFactMap) -> Result<()> {
        let mut result = Ok(());
        if let Some(imports) = present(block.get("imports")) {
            for item in imports.as_sequence().context("expected imports list")? {
                result = result.and(self.import(item, dir, facts));
            }
        }
        result
    }

    fn import(&mut self, item: &Value, dir: &Path, facts: &LangFactMap) -> Result<()> {
        let raw = present(item.get("resource"))
            .unwrap_or(item)
            .as_str()
            .context("invalid import")?;
        ensure!(
            !Path::new(raw).is_absolute()
                && present(item.get("exclude")).is_none()
                && present(item.get("type")).is_none_or(|v| v == "yaml" || v == "yml"),
            "unsupported import {raw}"
        );
        let target = normalize_path(&RepoPath::resolve_os_path(dir, raw));
        let optional = item
            .get("ignore_errors")
            .is_some_and(|v| v.as_bool() == Some(true) || v == "not_found");
        // A file outside the configured inventory can still exist. Only a
        // missing literal path is safe to ignore, never a glob or parameter.
        if optional
            && !facts.files.contains_key(&target)
            && !raw.contains(['%', '*', '?', '[', '{'])
            && matches!(target.try_exists(), Ok(false))
        {
            return Ok(());
        }
        ensure!(
            matches!(
                target.extension().and_then(|s| s.to_str()),
                Some("yaml" | "yml")
            ) && facts.files.contains_key(&target),
            "unresolved YAML import {raw}"
        );
        self.imports.push(target);
        Ok(())
    }

    fn entry(&mut self, id: &str, value: &Value, dir: &Path, facts: &LangFactMap) -> Result<()> {
        if matches!(id, "_defaults" | "_instanceof")
            || value.as_str().is_some_and(|v| v.starts_with('@'))
            || present(value.get("alias")).is_some()
        {
            return Ok(());
        }
        ensure!(
            value.is_null() || value.is_mapping() || value.is_sequence(),
            "unsupported definition"
        );
        for flag in ["synthetic", "abstract"] {
            if let Some(v) = present(value.get(flag)) {
                if v.as_bool().context("expected boolean service flag")? {
                    return Ok(());
                }
            }
        }
        if let Some(resource) = present(value.get("resource")) {
            return resource::expand(id, resource, value, dir, facts, &mut self.classes);
        }
        let name = match present(value.get("class")) {
            Some(class) => class.as_str().context("expected class name")?,
            None => id,
        };
        let name = name.strip_prefix('\\').unwrap_or(name);
        if name.split('\\').all(identifier) {
            self.names
                .insert(name.replace('\\', ".").to_ascii_lowercase());
        }
        Ok(())
    }
}

fn present(value: Option<&Value>) -> Option<&Value> {
    value.filter(|v| !v.is_null())
}

fn identifier(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().enumerate().all(|(i, b)| {
            b == b'_' || b.is_ascii_alphabetic() || !b.is_ascii() || (i > 0 && b.is_ascii_digit())
        })
}
