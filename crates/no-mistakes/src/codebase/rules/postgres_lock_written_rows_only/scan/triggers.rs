use crate::codebase::postgres::{
    CatalogCoverage, CatalogTriggerWrite, CatalogTriggerWrites, SchemaCatalog, TriggerEvent,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) struct Triggers<'a> {
    catalog: Option<&'a SchemaCatalog>,
    sources: BTreeMap<&'a str, Vec<&'a CatalogTriggerWrites>>,
}
impl<'a> Triggers<'a> {
    pub fn new(catalog: Option<&'a SchemaCatalog>) -> anyhow::Result<Self> {
        let effects = catalog
            .filter(|catalog| catalog.coverage() == CatalogCoverage::Complete)
            .map(SchemaCatalog::trigger_write_effects)
            .transpose()?
            .unwrap_or_default();
        let mut sources: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for effect in effects {
            sources
                .entry(effect.source_relation.as_str())
                .or_default()
                .push(effect);
        }
        Ok(Self { catalog, sources })
    }
    pub fn canonical<'b>(&'b self, relation: &'b str) -> &'b str {
        self.catalog
            .and_then(|catalog| catalog.relation(relation))
            .map(|table| table.name.as_str())
            .unwrap_or(relation)
    }
    pub fn relations(&self, writes: &[CatalogTriggerWrite]) -> BTreeSet<String> {
        let mut relations = BTreeSet::new();
        let mut seen = BTreeSet::new();
        let mut pending: VecDeque<_> = writes.iter().map(|write| (write, 0)).collect();
        while let Some((write, depth)) = pending.pop_front() {
            if depth >= 32
                || !seen.insert((
                    write.relation.as_str(),
                    write.event as u8,
                    write.columns.clone(),
                ))
            {
                continue;
            }
            for trigger in self
                .sources
                .get(self.canonical(&write.relation))
                .into_iter()
                .flatten()
            {
                if !trigger.events.contains(&write.event)
                    || (write.event == TriggerEvent::Update
                        && !trigger.update_columns.is_empty()
                        && !trigger
                            .update_columns
                            .iter()
                            .any(|column| write.columns.contains(column)))
                {
                    continue;
                }
                for target in &trigger.writes {
                    relations.insert(self.canonical(&target.relation).to_owned());
                    pending.push_back((target, depth + 1));
                }
            }
        }
        relations
    }
}

pub(super) fn trigger_file(
    root: &std::path::Path,
    options: &super::super::CompiledOptions,
    path: &std::path::Path,
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &dyn crate::codebase::check_facts::SqlFactContext,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let mut out = super::Output::new(options, facts);
    let file = crate::codebase::ts_source::relative_slash_path(root, path);
    let Some(schema) = facts.prepared().postgres_readable_schema(path)? else {
        options.incomplete_files.insert(file);
        return Ok(out.into_findings());
    };
    options.checked_files.insert(file.clone());
    if schema
        .unanalyzable_statements
        .iter()
        .any(|statement| !statement.valid_unsupported)
    {
        options.incomplete_files.insert(file.clone());
    }
    let source = sources.read_source_path(path)?;
    for &line in &schema.trigger_row_lock_lines {
        let call = crate::codebase::postgres::EmbeddedSqlCall {
            line: line as u32,
            ..Default::default()
        };
        let site = super::Site {
            file: &file,
            source: &source,
            call: &call,
        };
        out.emit(&site, super::super::TRIGGER_LOCK, None, None, "a PL/pgSQL trigger function takes a row lock hidden from its callers; move coordination to a visible write path");
    }
    Ok(out.into_findings())
}
