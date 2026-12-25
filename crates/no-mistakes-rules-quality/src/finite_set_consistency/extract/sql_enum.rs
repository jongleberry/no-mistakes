use super::{strip_sql_comments, BTreeSet};
use regex::{Captures, Regex};
use std::sync::LazyLock;

const IDENTIFIER: &str = r#""(?:[^"]|"")+"|[\w$]+"#;

static DECLARATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)\bCREATE\s+TYPE\s+(?:({IDENTIFIER})\s*\.\s*)?({IDENTIFIER})\s+AS\s+ENUM\s*\("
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
    start: usize,
    body: usize,
}

/// The target is a plain name in configuration, so letter case is a preference
/// and not a requirement: PostgreSQL folds an unquoted name to lowercase.
pub fn extract(source: &str, target: &str) -> SqlEnum {
    let source = strip_sql_comments(source);
    let (schema, name) = TARGET.captures(target).map_or_else(
        || (None, target.to_string()),
        |found| {
            (
                part(&found, 1, false),
                part(&found, 2, false).unwrap_or_default(),
            )
        },
    );
    let mut found: Vec<_> = DECLARATION
        .captures_iter(&source)
        .filter_map(|found| {
            let whole = found.get(0)?;
            Some(Candidate {
                schema: part(&found, 1, true),
                name: part(&found, 2, true)?,
                start: whole.start(),
                body: whole.end(),
            })
        })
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
    let names: BTreeSet<_> = found.iter().map(Candidate::qualified).collect();
    let Some(first) = found.first() else {
        return SqlEnum {
            line: 1,
            ..Default::default()
        };
    };
    let line = source[..first.start].matches('\n').count() + 1;
    if names.len() > 1 {
        return SqlEnum {
            line,
            ambiguous: names,
            ..Default::default()
        };
    }
    SqlEnum {
        line,
        values: labels(&source[first.body..]),
        ..Default::default()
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

fn prefer(found: &mut Vec<Candidate>, wanted: impl Fn(&Candidate) -> bool) {
    if found.iter().any(&wanted) {
        found.retain(wanted);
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
