//! SQL enums by name.
use super::BTreeSet;
use no_mistakes_postgres_sql::schema_state::{enum_declarations, SqlEnumDeclaration};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const IDENTIFIER: &str = r#""(?:[^"]|"")+"|[\w$]+"#;

static TARGET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^\s*(?:({IDENTIFIER})\s*\.\s*)?({IDENTIFIER})\s*$"
    ))
    .expect("enum target pattern is valid")
});

#[derive(Debug, Default)]
pub struct SqlEnum {
    pub line: usize,
    pub incomplete: bool,
    pub values: BTreeSet<String>,
    /// Every enum the target could mean, when it could mean more than one.
    pub ambiguous: BTreeSet<String>,
}

struct Candidate {
    schema: Option<String>,
    name: String,
    line: usize,
    labels: Option<BTreeSet<String>>,
}

/// Parsed SQL enum declarations for one file, reusable across multiple targets.
pub struct SqlEnumFile {
    candidates: Vec<Candidate>,
}

/// Parses every `CREATE TYPE ... AS ENUM` declaration of a SQL file once.
pub fn parse(source: &str) -> SqlEnumFile {
    SqlEnumFile {
        candidates: candidates(source),
    }
}

impl SqlEnumFile {
    /// Looks up `target` (optionally schema-qualified or quoted) in the parsed
    /// declarations. Letter case is a preference and not a requirement:
    /// PostgreSQL folds an unquoted name to lowercase.
    pub fn find(&self, target: &str) -> SqlEnum {
        let (schema, name) = TARGET.captures(target).map_or_else(
            || (None, target.to_string()),
            |found| (part(&found, 1), part(&found, 2).unwrap_or_default()),
        );
        let mut found: Vec<&Candidate> = self
            .candidates
            .iter()
            .filter(|candidate| {
                candidate.name.eq_ignore_ascii_case(&name)
                    && schema.as_ref().is_none_or(|schema| {
                        let written = candidate.schema.as_ref();
                        written.is_some_and(|written| written.eq_ignore_ascii_case(schema))
                    })
            })
            .collect();
        prefer(&mut found, |candidate| candidate.name == name);
        prefer(&mut found, |candidate| candidate.schema == schema);
        let names: BTreeSet<_> = found.iter().map(|c| c.qualified()).collect();
        let Some(first) = found.first().copied() else {
            return SqlEnum {
                line: 1,
                ..Default::default()
            };
        };
        if names.len() > 1 {
            return SqlEnum {
                line: first.line,
                ambiguous: names,
                ..Default::default()
            };
        }
        SqlEnum {
            line: first.line,
            incomplete: first.labels.is_none()
                || found.iter().any(|other| other.labels != first.labels),
            values: first.labels.clone().unwrap_or_default(),
            ..Default::default()
        }
    }
}

/// The target is a name in configuration, optionally schema-qualified or quoted.
/// Letter case is a preference and not a requirement: PostgreSQL folds an
/// unquoted name to lowercase.
pub fn extract(source: &str, target: &str) -> SqlEnum {
    parse(source).find(target)
}

/// Every enum of the source, in source order.
fn candidates(source: &str) -> Vec<Candidate> {
    let read = enum_declarations(source);
    let mut found: Vec<_> = read.declared.into_iter().map(Candidate::from).collect();
    found.sort_by_key(|candidate| candidate.line);
    found
}

impl From<SqlEnumDeclaration> for Candidate {
    fn from(declared: SqlEnumDeclaration) -> Self {
        Self {
            schema: declared.name.schema,
            name: declared.name.name,
            line: declared.line,
            labels: declared.labels.map(|labels| labels.into_iter().collect()),
        }
    }
}

impl Candidate {
    fn qualified(&self) -> String {
        match &self.schema {
            Some(schema) => format!("{schema}.{}", self.name),
            None => self.name.clone(),
        }
    }
}

fn prefer(found: &mut Vec<&Candidate>, wanted: impl Fn(&Candidate) -> bool) {
    if found.iter().any(|c| wanted(c)) {
        found.retain(|c| wanted(c));
    }
}

fn part(found: &Captures<'_>, index: usize) -> Option<String> {
    let text = found.get(index)?.as_str();
    Some(match text.strip_prefix('"') {
        Some(quoted) => quoted[..quoted.len() - 1].replace("\"\"", "\""),
        None => text.to_string(),
    })
}
