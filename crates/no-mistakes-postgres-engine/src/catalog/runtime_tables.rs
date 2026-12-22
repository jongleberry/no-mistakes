use super::{fallback, names, CatalogColumn, SchemaCatalog};
use anyhow::{ensure, Context, Result};
use no_mistakes_postgres_sql::idents::{is_temporary_schema, parse_relation_identity};
use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeTableDeclaration {
    pub pattern: String,
    pub template: String,
}

#[derive(Debug, Default)]
pub struct RuntimeTablePatterns(Vec<(Regex, String)>);

impl RuntimeTablePatterns {
    pub fn compile(declarations: &[RuntimeTableDeclaration]) -> Result<Self> {
        declarations
            .iter()
            .enumerate()
            .map(|(index, declaration)| {
                let field = format!("postgresCatalog.runtimeTables[{index}]");
                ensure!(
                    !declaration.pattern.trim().is_empty(),
                    "{field}.pattern is empty"
                );
                let pattern = compile_pattern(&declaration.pattern).with_context(|| {
                    format!("{field}.pattern is not a valid regular expression")
                })?;
                let template = parse_relation_identity(&declaration.template)
                    .filter(|name| matches!(names::parts(name).len(), 1 | 2))
                    .with_context(|| format!("{field}.template must name a PostgreSQL table"))?;
                Ok((pattern, template))
            })
            .collect::<Result<Vec<_>>>()
            .map(Self)
    }
}

fn compile_pattern(pattern: &str) -> Result<Regex, regex::Error> {
    Regex::new(pattern)?;
    Regex::new(&format!(r"\A(?:{pattern})\z")).or_else(|_| {
        // A trailing free-spacing comment consumes the wrapper until the next newline.
        Regex::new(&format!("\\A(?:{pattern}\n)\\z"))
    })
}

#[derive(Debug, Clone, Default)]
pub(super) struct RuntimeTableShapes(Vec<(Regex, Option<String>)>);

/// Whether a published SQL interpolation marker stands in for a relation.
pub fn is_placeholder_relation(name: &str) -> bool {
    const MARKER: &str = "sql_placeholder_";
    let lower = name.to_ascii_lowercase();
    lower == "sql_dynamic_outer.column"
        || (lower.contains(MARKER)
            && names::parts(&lower).iter().any(|component| {
                component
                    .split(MARKER)
                    .skip(1)
                    .any(|suffix| suffix.as_bytes().first().is_some_and(u8::is_ascii_digit))
            }))
}

impl SchemaCatalog {
    pub fn bind_runtime_tables(&mut self, patterns: &RuntimeTablePatterns) {
        self.runtime_tables = RuntimeTableShapes(
            patterns
                .0
                .iter()
                .map(|(pattern, template)| {
                    let key = self.bounded_relation(template).and_then(|table| {
                        let key = names::normalize_table_name(&table.name);
                        (!self.unknown_columns.contains(&key)
                            && self.skipped.columns(&table.name).is_none())
                        .then_some(key)
                    });
                    (pattern.clone(), key)
                })
                .collect(),
        );
    }

    /// Column shape for a known physical table or a declared runtime table.
    pub fn relation_columns(&self, name: &str) -> Option<&[CatalogColumn]> {
        if let Some(table) = self.relation(name) {
            return Some(&table.columns);
        }
        self.runtime_table_shape(name)
    }

    /// A declaration supplies only columns, and only for a name absent from the catalog.
    pub fn runtime_table_columns(&self, name: &str) -> Option<&[CatalogColumn]> {
        if self.runtime_tables.0.is_empty() || self.proven_relation(name).is_some() {
            return None;
        }
        self.runtime_table_shape(name)
    }

    fn runtime_table_shape(&self, name: &str) -> Option<&[CatalogColumn]> {
        if self.runtime_tables.0.is_empty()
            || self.has_skipped_relation(name)
            || self.view_relation(name).is_some()
            || self.builtin_relation(name).is_some()
        {
            return None;
        }

        let name = names::normalize_table_name(name);
        if is_placeholder_relation(&name) {
            return None;
        }
        let (schema, bare) = names::split_key(&name);
        if schema.as_deref().is_some_and(is_temporary_schema) {
            return None;
        }
        if schema.is_none() {
            let tables = self
                .relation_fallback
                .get_or_init(|| fallback::build(&self.model_tables));
            let views = self
                .view_fallback
                .get_or_init(|| fallback::build(&self.views));
            if tables.unique.contains_key(&bare) || views.unique.contains_key(&bare) {
                return None;
            }
        }
        let mut matches = self
            .runtime_tables
            .0
            .iter()
            .filter(|(pattern, _)| pattern.is_match(&name));
        let (_, key) = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        let table = self.model_tables.get(key.as_ref()?)?;
        Some(&table.columns)
    }
}
