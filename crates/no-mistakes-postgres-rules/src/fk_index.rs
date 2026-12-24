use no_mistakes_postgres_sql::{SqlCreateIndexMetadata, SqlForeignKeyMetadata, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_failure, RuleSources};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod compile;
pub use compile::{compile_options, CompiledOptions, Options as RuleOptions};

pub const RULE_ID: &str = "postgres-fk-index";
pub const DEFAULT_ALLOW_DIRECTIVE: &str = "fk-index-allow";

#[derive(Clone, Debug)]
pub struct Options {
    pub allow_directive: String,
    pub allowed_columns: BTreeSet<String>,
    pub allowed_tables: BTreeSet<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            allow_directive: DEFAULT_ALLOW_DIRECTIVE.to_string(),
            allowed_columns: BTreeSet::new(),
            allowed_tables: BTreeSet::new(),
        }
    }
}

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
    audit_stale_allowlist: bool,
) -> Vec<RuleFinding> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let indexes = indexes_by_table(&facts);
    let mut used_columns = BTreeSet::new();
    let mut used_tables = BTreeSet::new();
    let mut findings = Vec::new();
    for file in &facts {
        let rel = relative_slash_path(root, &file.path);
        let source = match sources.read_source_path(&file.path) {
            Ok(source) => source,
            Err(error) => {
                findings.push(read_failure(root, &file.path, RULE_ID, &error));
                continue;
            }
        };
        for fk in &file.foreign_keys {
            findings.extend(scan_fk(
                &rel,
                &source,
                fk,
                &indexes,
                opts,
                &mut used_columns,
                &mut used_tables,
            ));
        }
    }
    if audit_stale_allowlist {
        findings.extend(stale_allowlist(opts, &used_columns, &used_tables));
    }
    findings
}

pub fn scan_fk(
    rel: &str,
    source: &str,
    fk: &SqlForeignKeyMetadata,
    indexes: &BTreeMap<String, Vec<&SqlCreateIndexMetadata>>,
    opts: &Options,
    used_columns: &mut BTreeSet<String>,
    used_tables: &mut BTreeSet<String>,
) -> Vec<RuleFinding> {
    let Some(column) = fk.column_names.first() else {
        return Vec::new();
    };
    if opts.allowed_tables.contains(&fk.table_name) {
        used_tables.insert(fk.table_name.clone());
        return Vec::new();
    }
    let table_indexes = indexes
        .get(&fk.table_name)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if table_indexes.iter().any(|index| covers(index, column)) {
        return Vec::new();
    }
    if [Some(fk.line), fk.table_line]
        .into_iter()
        .flatten()
        .any(|line| directive_on_line(source, line, &opts.allow_directive))
    {
        return Vec::new();
    }
    let key = format!("{}.{}", fk.table_name, column);
    if opts.allowed_columns.contains(&key) {
        used_columns.insert(key);
        return Vec::new();
    }
    vec![RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: fk.line.max(1),
        message: format!(
            "{key}: foreign key has no leading btree/hash index (predicate must be absent or `WHERE {column} IS NOT NULL`)"
        ),
        import: None,
        target: Some(key),
    }]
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

pub fn directive_on_line(source: &str, line: usize, directive: &str) -> bool {
    if directive.is_empty() || line == 0 {
        return false;
    }
    source
        .lines()
        .nth(line - 1)
        .is_some_and(|text| text.contains("--") && text.contains(directive))
}

fn stale_allowlist(
    opts: &Options,
    used_columns: &BTreeSet<String>,
    used_tables: &BTreeSet<String>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for column in &opts.allowed_columns {
        if used_columns.contains(column) {
            continue;
        }
        findings.push(stale("allowedColumns", column));
    }
    for table in &opts.allowed_tables {
        if used_tables.contains(table) {
            continue;
        }
        findings.push(stale("allowedTables", table));
    }
    findings
}

fn stale(kind: &str, entry: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: entry.to_string(),
        line: 1,
        message: format!("stale postgres-fk-index {kind} entry: {entry}"),
        import: None,
        target: Some(entry.to_string()),
    }
}
