use crate::migration_history::{HistoryCache, HistoryGap};
use no_mistakes_postgres_sql::{SqlCreateIndexMetadata, SqlForeignKeyMetadata, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, reread_source, RuleSources};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod allowlist;
mod compile;
mod history;
pub use allowlist::directive_on_line;
use allowlist::{stale_allowlist, UsedEntries};
pub use compile::{compile_options, CompiledOptions, Options as RuleOptions};
use history::IndexVerdict;

pub const RULE_ID: &str = "postgres-fk-index";
pub const DEFAULT_ALLOW_DIRECTIVE: &str = "fk-index-allow";

#[derive(Clone, Debug)]
pub struct Options {
    pub allow_directive: String,
    /// Each entry with its index in the option list.
    pub allowed_columns: BTreeMap<String, usize>,
    pub allowed_tables: BTreeMap<String, usize>,
    pub config: ConfigEntries,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allow_directive: DEFAULT_ALLOW_DIRECTIVE.to_string(),
            allowed_columns: BTreeMap::new(),
            allowed_tables: BTreeMap::new(),
            config: ConfigEntries::default(),
        }
    }
}

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
    audit_stale_allowlist: bool,
    cache: &HistoryCache,
) -> Vec<RuleFinding> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let mut used = UsedEntries::default();
    let mut findings = Vec::new();
    let mut unreadable = BTreeSet::new();
    for file in &facts {
        if let Err(error) = sources.read_source_path(&file.path) {
            findings.push(read_failure(root, &file.path, RULE_ID, &error));
            unreadable.insert(&file.path);
        }
    }
    for decision in history::decide(root, &facts, cache) {
        if unreadable.contains(&decision.facts.path) {
            continue;
        }
        let directive_on = |file: &Path, line| {
            reread_source(sources, file).is_some_and(|source| {
                allowlist::has_directive(
                    &source,
                    line,
                    &opts.allow_directive,
                    if file.extension().is_some_and(|ext| ext == "py") {
                        "#"
                    } else {
                        "--"
                    },
                )
            })
        };
        let allowed = [Some(decision.fk.line), decision.fk.table_line]
            .into_iter()
            .flatten()
            .any(|line| directive_on(&decision.facts.path, line))
            || matches!(&decision.verdict, IndexVerdict::Missing(Some(at))
                if directive_on(&root.join(&at.file), at.line));
        findings.extend(scan_fk(
            &decision.file,
            decision.fk,
            &decision.verdict,
            allowed,
            opts,
            &mut used,
        ));
    }
    if audit_stale_allowlist {
        findings.extend(stale_allowlist(opts, &used));
    }
    findings
}

/// Statements that leave the index of a foreign key undecided.
pub fn history_gaps(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    opts: &Options,
    cache: &HistoryCache,
) -> BTreeSet<HistoryGap> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    history::decide(root, &facts, cache)
        .into_iter()
        .filter(|decision| {
            let column = decision.fk.column_names.first();
            let table = &decision.fk.table_name;
            !opts.allowed_tables.contains_key(table)
                && !column.is_some_and(|column| {
                    opts.allowed_columns
                        .contains_key(&format!("{table}.{column}"))
                })
        })
        .filter_map(|decision| match decision.verdict {
            IndexVerdict::Undecided(gap) => gap,
            _ => None,
        })
        .collect()
}

fn scan_fk(
    rel: &str,
    fk: &SqlForeignKeyMetadata,
    verdict: &IndexVerdict,
    allowed: bool,
    opts: &Options,
    used: &mut UsedEntries,
) -> Option<RuleFinding> {
    let column = fk.column_names.first()?;
    if matches!(verdict, IndexVerdict::Removed) {
        return None;
    }
    if opts.allowed_tables.contains_key(&fk.table_name) {
        used.tables.insert(fk.table_name.clone());
        return None;
    }
    if allowed || matches!(verdict, IndexVerdict::Covered) {
        return None;
    }
    let key = format!("{}.{}", fk.table_name, column);
    if opts.allowed_columns.contains_key(&key) {
        used.columns.insert(key);
        return None;
    }
    let IndexVerdict::Missing(dropped) = verdict else {
        return None;
    };
    let (file, line, message) = match dropped {
        Some(at) => (
            at.file.clone(),
            at.line,
            format!(
                "{key}: this statement drops the last leading btree/hash index of the foreign key at {rel}:{}",
                fk.line.max(1)
            ),
        ),
        None => (
            rel.to_string(),
            fk.line.max(1),
            format!(
                "{key}: foreign key has no leading btree/hash index (predicate must be absent or `WHERE {column} IS NOT NULL`)"
            ),
        ),
    };
    Some(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file,
        line,
        message,
        import: None,
        target: Some(key),
    })
}

pub fn covers(index: &SqlCreateIndexMetadata, column: &str) -> bool {
    let leading = index.leading_column.as_deref();
    if !leading.is_some_and(|name| name.eq_ignore_ascii_case(column)) {
        return false;
    }
    if !matches!(index.access_method.as_str(), "btree" | "hash") {
        return false;
    }
    if !index.has_predicate {
        return true;
    }
    index
        .not_null_predicate_column
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case(column))
}

pub fn indexes_by_table<'a>(
    schema: &[&'a SqlSchemaFileFacts],
) -> BTreeMap<String, Vec<&'a SqlCreateIndexMetadata>> {
    let mut indexes = BTreeMap::<String, Vec<&SqlCreateIndexMetadata>>::new();
    for &file in schema {
        for index in &file.indexes {
            indexes
                .entry(index.table_name.clone())
                .or_default()
                .push(index);
            if let Some((_, name)) = index.table_name.rsplit_once('.') {
                indexes.entry(name.to_string()).or_default().push(index);
            }
        }
    }
    indexes
}
