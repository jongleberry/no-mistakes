use super::super::{sql_rel, CompiledOptions, RULE_ID};
use super::{usable, SchemaCatalog};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{
    collect_prepared_schema_facts, CatalogIndexInfo, EmbeddedSqlOptions, SqlObligationVerdict,
    SqlVerdictStatus,
};
use crate::codebase::ts_source::SourceStore;
use no_mistakes_postgres_sql::{bound_expr, parse_postgres_expression, parse_postgres_sql};
use sqlparser::ast::Statement;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer, Whitespace};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const CHECK: &str = "narrower-partial-twin";

struct Partial<'a> {
    index: &'a CatalogIndexInfo,
    key: (Vec<String>, Vec<String>),
    conjuncts: BTreeSet<String>,
}

fn project(index: &CatalogIndexInfo) -> Option<Partial<'_>> {
    if index.access_method != "btree" || !usable(index) {
        return None;
    }
    let predicate = parse_postgres_expression(index.predicate.as_deref()?)?;
    let mut statements = parse_postgres_sql(&index.definition).ok()?.into_iter();
    let Statement::CreateIndex(definition) = statements.next()? else {
        return None;
    };
    if statements.next().is_some() || definition.columns.is_empty() {
        return None;
    }
    let mut conjuncts = Vec::new();
    bound_expr::conjuncts_of(&predicate, &mut conjuncts);
    Some(Partial {
        index,
        key: (
            definition.columns.iter().map(ToString::to_string).collect(),
            definition.include.iter().map(ToString::to_string).collect(),
        ),
        conjuncts: conjuncts.iter().map(ToString::to_string).collect(),
    })
}

pub(in crate::codebase::rules::postgres_redundant_index) struct Context<'a> {
    pub root: &'a Path,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub facts: &'a CheckFactMap,
    pub options: &'a CompiledOptions,
}

impl Context<'_> {
    pub(in crate::codebase::rules::postgres_redundant_index) fn advise(
        self,
        catalog_path: &str,
        catalog: &SchemaCatalog,
    ) -> anyhow::Result<()> {
        let mut creators = BTreeMap::<_, Vec<_>>::new();
        if !self.options.schema.sql_include.is_empty() {
            for file in collect_prepared_schema_facts(
                self.root,
                self.files,
                &self.options.schema,
                self.facts,
            )? {
                for index in &file.indexes {
                    let Some((table, name)) =
                        catalog.relation(&index.table_name).zip(index.name.as_ref())
                    else {
                        continue;
                    };
                    creators
                        .entry((table.name.clone(), name.clone()))
                        .or_default()
                        .push((&file.path, index.line));
                }
            }
        }
        for table in catalog.tables() {
            let indexes: Vec<_> = table.indexes.iter().filter_map(project).collect();
            for narrow in &indexes {
                if narrow.index.unique || narrow.index.primary || narrow.index.constraint_backed {
                    continue;
                }
                let Some(broad) = indexes
                    .iter()
                    .filter(|broad| {
                        narrow.key == broad.key
                            && narrow.conjuncts.len() > broad.conjuncts.len()
                            && narrow.conjuncts.is_superset(&broad.conjuncts)
                    })
                    .max_by_key(|broad| (broad.conjuncts.len(), &broad.index.name))
                else {
                    continue;
                };
                let key = (table.name.clone(), narrow.index.name.clone());
                let name = format!("{}.{}", key.0, key.1);
                if self
                    .options
                    .narrower_partial_twin_reasons
                    .contains_key(&name)
                {
                    continue;
                }
                let creator = creators.get(&key).and_then(|sites| match sites.as_slice() {
                    [(path, line)] => Some((*path, *line)),
                    _ => None,
                });
                let (file, line, source) = match creator {
                    Some((path, line)) => (
                        sql_rel(self.root, path),
                        line,
                        self.sources.read_source_path(path)?,
                    ),
                    None => (
                        catalog_path.into(),
                        catalog.table_line(&table.name),
                        self.sources
                            .read_source_path(&self.root.join(catalog_path))?,
                    ),
                };
                if creator.is_some() && has_reason(&source, line, &self.options.allow_directive) {
                    continue;
                }
                let start = std::iter::once(0)
                    .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
                    .nth(line.saturating_sub(1))
                    .unwrap_or(0) as u32;
                self.facts.record_sql_advisory(SqlObligationVerdict {
                    profile: EmbeddedSqlOptions::default(),
                    rule: RULE_ID.into(),
                    application: None,
                    subcheck: CHECK.into(),
                    file,
                    span: (start, start),
                    status: SqlVerdictStatus::Violation,
                    advisory: true,
                    evidence: None,
                    known_prefix: None,
                    helper_lines: Vec::new(),
                    residual_reasons: vec![format!(
                        "{name} has the same keys and a strictly narrower predicate than {}. Measure whether the narrower index helps and record a reason to keep it.",
                        broad.index.name,
                    )],
                });
            }
        }
        Ok(())
    }
}

fn has_reason(source: &str, line: usize, directive: &str) -> bool {
    let Ok(tokens) = Tokenizer::new(&PostgreSqlDialect {}, source).tokenize_with_location() else {
        return false;
    };
    tokens.iter().any(|token| {
        let token_line = token.span.start.line as usize;
        (token_line == line || token_line + 1 == line)
            && matches!(&token.token,
                Token::Whitespace(Whitespace::SingleLineComment { comment, prefix }) if prefix == "--"
                    && comment.trim().strip_prefix(directive)
                        .and_then(|rest| rest.strip_prefix(':'))
                        .is_some_and(|reason| !reason.trim().is_empty()))
    })
}
