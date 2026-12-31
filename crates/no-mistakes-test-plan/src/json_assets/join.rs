use super::keys::Origin;
use super::{diff, keys, ChangedFiles, ChangedKey, PlanArgs, RevisionSources, SourceStore};
use anyhow::{ensure, Context, Result};
use no_mistakes_core::config::v2::schema::{JsonKeyJoin, TestPlanJsonAsset};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

type Lookup = BTreeMap<String, BTreeSet<String>>;

pub(super) struct Joins<'a> {
    pub root: &'a Path,
    pub args: &'a PlanArgs,
    pub collected: &'a ChangedFiles,
    pub sources: &'a SourceStore,
    pub revisions: &'a RevisionSources,
    pub tables: BTreeMap<(JsonKeyJoin, bool), Lookup>,
}

impl Joins<'_> {
    pub fn keys(
        &mut self,
        path: &Path,
        policy: &TestPlanJsonAsset,
        start: Option<usize>,
    ) -> Result<(Vec<ChangedKey>, bool)> {
        let (before, after) = diff::endpoints(
            self.args,
            self.collected,
            self.sources,
            self.revisions,
            path,
        )?;
        let mut keys = if let Some(index) = start {
            let step = &policy.key_join[index];
            edited_rows(&before, &after, step).with_context(|| label(index, step))?
        } else {
            keys::changed_keys(
                &before,
                &after,
                policy.record_key.as_deref().unwrap_or("id"),
            )?
        };
        // Even an empty mapping must check for readers that bypass the join.
        let trace_readers = !keys.is_empty();
        let git = self.collected.git_files.iter().any(|file| file == path);
        for (index, step) in policy
            .key_join
            .iter()
            .enumerate()
            .skip(start.map_or(0, |i| i + 1))
        {
            if keys.is_empty() {
                break;
            }
            let table = self.table(step, git).with_context(|| label(index, step))?;
            let mut mapped = BTreeMap::new();
            for mut key in keys {
                if !key.object_ids.is_empty() {
                    // Arrays retain the union of all possible IDs. For ordinary
                    // objects a matching field at multiple levels may be a
                    // sibling record's ID, even when only one row matches.
                    let single_level = key.object_ids.len() == 1;
                    key.spellings.extend(key.object_ids);
                    let mut matches = key.spellings.iter().filter(|id| table.contains_key(*id));
                    ensure!(
                        key.origin == Origin::NestedRecord
                            || (single_level && matches.nth(1).is_none()),
                        "ambiguous JSON object ID for {:?} in {}",
                        key.name,
                        label(index, step)
                    );
                }
                for name in &key.spellings {
                    for alias in table.get(name).into_iter().flatten() {
                        let origin = key.origin.mapped(name);
                        let (added, source) = mapped
                            .entry(alias.clone())
                            .or_insert((key.added, origin.clone()));
                        *added &= key.added;
                        // A shared alias must survive if any matching path needs it.
                        if *source != origin {
                            *source = Origin::Ordinary;
                        }
                    }
                }
            }
            keys = literal_keys(mapped);
        }
        Ok((keys, trace_readers))
    }

    fn table(&mut self, step: &JsonKeyJoin, git: bool) -> Result<&Lookup> {
        let key = (step.clone(), git);
        if let std::collections::btree_map::Entry::Vacant(entry) = self.tables.entry(key.clone()) {
            let file = Path::new(&step.file);
            ensure!(
                file.components()
                    .all(|part| matches!(part, Component::Normal(_)))
                    && file.extension().is_some_and(|ext| ext == "json"),
                "expected a repository-relative JSON path"
            );
            let path = self.root.join(file);
            let mut table = Lookup::new();
            // A simultaneous edit can move a mapping. Follow both endpoints.
            if self.collected.files.contains(&path) {
                let (before, after) = diff::endpoints(
                    self.args,
                    self.collected,
                    self.sources,
                    self.revisions,
                    &path,
                )?;
                index_rows(&mut table, &before, step)?;
                index_rows(&mut table, &after, step)?;
            } else if git {
                let source = self
                    .revisions
                    .read_git_diff_head(&path)
                    .context("cannot read Git endpoint")?;
                index_rows(&mut table, &source, step)?;
            } else {
                index_rows(&mut table, &self.sources.read_path(&path)?, step)?;
            }
            entry.insert(table);
        }
        Ok(&self.tables[&key])
    }
}

fn label(index: usize, step: &JsonKeyJoin) -> String {
    format!("keyJoin step {} ({})", index + 1, step.file)
}

fn field<'a>(row: &'a Value, name: &str) -> Result<&'a str> {
    row.get(name)
        .and_then(Value::as_str)
        .with_context(|| format!("missing string field {name:?}"))
}

fn index_rows(table: &mut Lookup, source: &str, step: &JsonKeyJoin) -> Result<()> {
    for row in serde_json::from_str::<Vec<Value>>(source)? {
        table
            .entry(field(&row, &step.record_key)?.to_owned())
            .or_default()
            .insert(field(&row, &step.select)?.to_owned());
    }
    Ok(())
}

// Preserve order within each selected key because a loader may use the
// first matching row. Moving unrelated aliases does not change that lookup.
fn grouped_rows(source: &str, step: &JsonKeyJoin) -> Result<BTreeMap<String, Vec<Value>>> {
    let mut groups = BTreeMap::<String, Vec<Value>>::new();
    for row in serde_json::from_str::<Vec<Value>>(source)? {
        field(&row, &step.record_key)?;
        let alias = field(&row, &step.select)?.to_owned();
        groups.entry(alias).or_default().push(row);
    }
    Ok(groups)
}

fn edited_rows(before: &str, after: &str, step: &JsonKeyJoin) -> Result<Vec<ChangedKey>> {
    let old = grouped_rows(before, step)?;
    let new = grouped_rows(after, step)?;
    let mapped = old
        .keys()
        .chain(new.keys())
        .filter(|key| old.get(*key) != new.get(*key))
        .map(|key| (key.clone(), (!old.contains_key(key), Origin::Ordinary)))
        .collect();
    Ok(literal_keys(mapped))
}

fn literal_keys(mapped: BTreeMap<String, (bool, Origin)>) -> Vec<ChangedKey> {
    mapped
        .into_iter()
        .map(|(name, (added, origin))| ChangedKey {
            origin,
            object_ids: Vec::new(),
            spellings: BTreeSet::from([name.clone()]),
            name,
            added,
        })
        .collect()
}
