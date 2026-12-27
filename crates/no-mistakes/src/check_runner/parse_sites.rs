//! A migration can be checked by both the schema and statement parsers.
//! The latter reports the start line but has no statement head. Pair those
//! diagnostics only when the line has a single distinct statement head.
//! Without schema diagnostics, group raw SQL failures by start line.
use no_mistakes::codebase::rules::{postgres_unanalyzable_schema::parse_gap, RuleFinding};
use std::borrow::Cow;
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct Sites<'a> {
    heads: BTreeMap<(&'a str, usize), Option<&'a str>>,
}

impl<'a> Sites<'a> {
    pub(crate) fn index(findings: impl Iterator<Item = &'a RuleFinding>) -> Self {
        let mut sites = Self::default();
        for f in findings {
            if let Some((head, _)) = parse_gap(f) {
                let slot = sites.heads.entry((&f.file, f.line)).or_insert(Some(head));
                if *slot != Some(head) {
                    *slot = None;
                }
            }
        }
        sites
    }

    pub(crate) fn get(&self, f: &'a RuleFinding) -> Option<(Option<&'a str>, Cow<'a, str>)> {
        if let Some((head, prefix)) = parse_gap(f) {
            return Some((Some(head), Cow::Borrowed(prefix)));
        }
        let prefix = raw_prefix(f)?;
        let head = match self.heads.get(&(f.file.as_str(), f.line)) {
            Some(Some(head)) => Some(*head),
            None if sql_file(f) => None,
            _ => return None,
        };
        Some((head, prefix))
    }
}

// Keep embedded executor failures separate from migration diagnostics.
pub(crate) fn sql_file(f: &RuleFinding) -> bool {
    std::path::Path::new(&f.file)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("sql"))
}

// Match only known parse failures. Other findings at the same position,
// including unproven predicates and actual violations, remain independent.
pub(crate) fn raw_prefix(f: &RuleFinding) -> Option<Cow<'_, str>> {
    // Advisory verdicts use the runner's native SQL translation, including
    // the UUID predicate rule whose target differs from native-sql-parse.
    if let Some(rest) = super::results::advisories::sql::unparsed_sql(&f.rule)
        .and_then(|text| f.message.strip_suffix(text))
    {
        let location = format!("{}:{}: ", f.file, f.line);
        // Application labels follow the location. Configured messages precede it.
        if let Some((prefix, label)) = rest.rsplit_once(&location) {
            if label.is_empty() {
                return Some(Cow::Borrowed(prefix));
            }
            if (label.starts_with("application \"") || label.starts_with("application #"))
                && label.ends_with(": ")
            {
                return Some(Cow::Owned(format!("{prefix}{label}")));
            }
        }
    }
    let message = match f.rule.as_str() {
        "postgres-bounded-statements" => "SQL could not be analyzed for bounded statements",
        "postgres-explicit-columns" => "SQL could not be analyzed for explicit columns",
        "postgres-generated-column-predicates" => "SQL could not be analyzed for generated column predicates",
        "postgres-no-transformed-uuid-predicates" => "SQL could not be parsed, so a predicate that transforms a UUID column cannot be ruled out; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        "postgres-required-predicates" => "SQL could not be analyzed for required predicates",
        "postgres-sql-shape-policy" => "SQL could not be analyzed for shape policy",
        _ => return None,
    };
    f.message
        .strip_suffix(&format!("{}:{}: {message}", f.file, f.line))
        .map(Cow::Borrowed)
}
