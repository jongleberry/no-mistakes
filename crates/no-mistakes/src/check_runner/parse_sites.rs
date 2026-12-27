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
    let advisory = super::results::advisories::sql::unparsed_sql(&f.rule).or_else(|| {
        (f.rule == "postgres-no-offset" && sql_file(f)).then_some(
            "executed SQL could not be parsed; rewrite it as parseable SQL, or set unanalyzable: ignore",
        )
    });
    if let Some(rest) = advisory.and_then(|text| f.message.strip_suffix(text)) {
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
        // These two rules omit the location from the message. Match only
        // parser failures, never a wildcard mapping or an inventory change.
        "postgres-conflict-ordering" if sql_file(f) => return f.message.strip_suffix(
            "keep INSERT ... ON CONFLICT SQL statically parseable so canonical ordering can be checked"
        ).map(Cow::Borrowed),
        "postgres-lock-inventory" if sql_file(f) => return inventory_prefix(&f.message).map(Cow::Borrowed),
        "postgres-lock-reason" if sql_file(f) => "cannot verify postgres-lock-reason (SQL could not be parsed completely). Make the configured SQL or helper call statically analyzable, suppress with `no-mistakes-disable-next-line postgres-lock-reason: reason`, or set options.unanalyzable to advise or ignore",
        "postgres-no-offset" if sql_file(f) => "SQL could not be analyzed for OFFSET; rewrite it as parseable SQL, or set unanalyzableSql: ignore",
        "postgres-no-duplicate-keyed-lookups" if sql_file(f) => "SQL could not be parsed, so duplicate keyed lookups cannot be checked; rewrite it as parseable SQL, or set unanalyzable: advise or ignore",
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

/// Inventory numbers repeated gaps on a line. Match the parser diagnostic
/// only, leaving baseline growth and failed baseline scans independent.
fn inventory_prefix(message: &str) -> Option<&str> {
    let (prefix, suffix) = message
        .strip_suffix("). Make the configured SQL or helper call statically analyzable")?
        .rsplit_once("incomplete PostgreSQL lock inventory (SQL could not be parsed completely")?;
    if suffix.is_empty() {
        return Some(prefix);
    }
    let (index, total) = suffix.strip_prefix(", occurrence ")?.split_once(" of ")?;
    let index = index.parse::<usize>().ok()?;
    let total = total.parse::<usize>().ok()?;
    (total > 1 && (1..=total).contains(&index)).then_some(prefix)
}
