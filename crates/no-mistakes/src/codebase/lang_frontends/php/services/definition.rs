use super::{identifier, present, resource, LangFactMap, Services};
use anyhow::{ensure, Context, Result};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct Definition {
    id: String,
    class: Option<String>,
    parent: Option<String>,
    template: bool,
    factory: bool,
}

// Keep conflicting definitions ambiguous. Picking one by file traversal order
// could silently hide a test-specific override.
pub(super) type Parents<'a> = BTreeMap<&'a str, Option<&'a Definition>>;

impl Services {
    pub(super) fn index<'a>(&'a self, parents: &mut Parents<'a>) {
        for definition in &self.definitions {
            parents
                .entry(&definition.id)
                .and_modify(|slot| *slot = None)
                .or_insert(Some(definition));
        }
    }

    pub(super) fn entry(
        &mut self,
        id: &str,
        value: &Value,
        dir: &Path,
        facts: &LangFactMap,
    ) -> Result<()> {
        let result = self.register(id, value, dir, facts);
        // An anonymous definition can occur anywhere inside an argument,
        // property, call, factory, configurator or inherited binding.
        ensure!(!inline(value), "inline !service definition");
        result
    }

    fn register(&mut self, id: &str, value: &Value, dir: &Path, facts: &LangFactMap) -> Result<()> {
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
        ensure!(
            present(value.get("stack")).is_none(),
            "unsupported service stack"
        );
        let flag = |key: &str| {
            present(value.get(key))
                .map_or(Some(false), Value::as_bool)
                .context("expected boolean service flag")
        };
        if flag("synthetic")? {
            return Ok(());
        }
        let template = flag("abstract")?;
        if let Some(resource) = present(value.get("resource")) {
            ensure!(
                !template && present(value.get("parent")).is_none(),
                "unsupported resource template"
            );
            return resource::expand(id, resource, value, dir, facts, &mut self.classes);
        }
        let text = |key: &str| {
            present(value.get(key))
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .with_context(|| format!("expected string {key}"))
                })
                .transpose()
        };
        self.definitions.push(Definition {
            id: id.to_owned(),
            class: text("class")?,
            parent: text("parent")?,
            template,
            factory: present(value.get("factory")).is_some(),
        });
        Ok(())
    }

    pub(super) fn resolve(
        &self,
        parents: &Parents<'_>,
        names: &mut BTreeSet<String>,
    ) -> Result<()> {
        let mut result = Ok(());
        for definition in self.definitions.iter().filter(|d| !d.template) {
            result = result.and(
                definition
                    .resolve(parents, names)
                    .with_context(|| format!("service {}", definition.id)),
            );
        }
        result
    }
}

impl Definition {
    fn resolve(&self, parents: &Parents<'_>, names: &mut BTreeSet<String>) -> Result<()> {
        let mut current = self;
        let mut seen = BTreeSet::new();
        let mut class = self.class.as_deref();
        let mut factory = self.factory;
        while let Some(id) = current.parent.as_deref() {
            ensure!(seen.insert(id), "cyclic parent {id}");
            current = parents
                .get(id)
                .copied()
                .flatten()
                .with_context(|| format!("missing or ambiguous parent {id}"))?;
            class = class.or(current.class.as_deref());
            factory |= current.factory;
        }
        let name = class.unwrap_or(&current.id);
        let name = name.strip_prefix('\\').unwrap_or(name);
        ensure!(name.split('\\').all(identifier), "unresolved class {name}");
        names.insert(name.replace('\\', ".").to_ascii_lowercase());
        ensure!(
            class.is_some() || !factory,
            "factory without explicit class"
        );
        Ok(())
    }
}

fn inline(value: &Value) -> bool {
    match value {
        Value::Tagged(tagged) => tagged.tag == "service" || inline(&tagged.value),
        Value::Mapping(map) => map.values().any(inline),
        Value::Sequence(items) => items.iter().any(inline),
        _ => false,
    }
}
