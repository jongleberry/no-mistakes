//! SQL enums by name.
//!
//! The SQL parser reads every `CREATE TYPE … AS ENUM` that is a statement of its
//! own. The text search below is only for what it leaves unread. The body of a
//! `DO` block is procedural code, and a statement that does not parse, such as
//! one with a psql command or a template placeholder, has no syntax tree.
use super::{strip_sql_comments, BTreeSet};
use no_mistakes_postgres_sql::schema_state::{enum_declarations, SqlEnumDeclaration};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const IDENTIFIER: &str = r#""(?:[^"]|"")+"|[\w$]+"#;

/// A string is matched first, so that a declaration quoted in it is not found.
static DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)'(?:[^']|'')*'|\bCREATE\s+TYPE\s+(?:({IDENTIFIER})\s*\.\s*)?({IDENTIFIER})\s+AS\s+ENUM\s*\("
    ))
    .expect("enum declaration pattern is valid")
});

static TARGET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"^\s*(?:({IDENTIFIER})\s*\.\s*)?({IDENTIFIER})\s*$"
    ))
    .expect("enum target pattern is valid")
});

#[derive(Debug, Default)]
pub struct SqlEnum {
    pub line: usize,
    pub values: BTreeSet<String>,
    /// Every enum the target could mean, when it could mean more than one.
    pub ambiguous: BTreeSet<String>,
}

struct Candidate {
    schema: Option<String>,
    name: String,
    line: usize,
    labels: BTreeSet<String>,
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
            |found| {
                (
                    part(&found, 1, false),
                    part(&found, 2, false).unwrap_or_default(),
                )
            },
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
            values: first.labels.clone(),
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
    for span in read.unread {
        let text = strip_sql_comments(&source[span.start.offset..span.end.offset]);
        found.extend(DECLARATION.captures_iter(&text).filter_map(|found| {
            let whole = found.get(0)?;
            Some(Candidate {
                schema: part(&found, 1, true),
                name: part(&found, 2, true)?,
                line: span.start.line + text[..whole.start()].matches('\n').count(),
                labels: labels(&text[whole.end()..]),
            })
        }));
    }
    found.sort_by_key(|candidate| candidate.line);
    found
}

impl From<SqlEnumDeclaration> for Candidate {
    fn from(declared: SqlEnumDeclaration) -> Self {
        Self {
            schema: declared.name.schema,
            name: declared.name.name,
            line: declared.line,
            labels: declared.labels.into_iter().collect(),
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

fn part(found: &Captures<'_>, index: usize, fold: bool) -> Option<String> {
    let text = found.get(index)?.as_str();
    Some(match text.strip_prefix('"') {
        Some(quoted) => quoted[..quoted.len() - 1].replace("\"\"", "\""),
        None if fold => text.to_ascii_lowercase(),
        None => text.to_string(),
    })
}

/// Labels up to the closing parenthesis. An unclosed list proves no label.
fn labels(body: &str) -> BTreeSet<String> {
    let mut values = BTreeSet::new();
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == ')' {
            return values;
        }
        if ch != '\'' {
            continue;
        }
        let mut value = String::new();
        while let Some(ch) = chars.next() {
            if ch != '\'' {
                value.push(ch);
            } else if chars.next_if_eq(&'\'').is_some() {
                value.push('\'');
            } else {
                values.insert(value);
                break;
            }
        }
    }
    BTreeSet::new()
}
