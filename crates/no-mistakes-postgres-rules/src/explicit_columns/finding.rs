use super::{StarPolicy, RULE_ID};
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::statements::SqlStarProjectionFact;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn sql_finding(file: &str, line: usize, message: &str, target: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {message}"),
        import: None,
        target: Some(target.to_string()),
    }
}

pub(super) fn star_finding_for_relation(
    file: &str,
    line: usize,
    kind: &str,
    verb: &str,
    relation: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Option<RuleFinding> {
    let text = relation_message(kind, verb, relation, opts, catalog)?;
    Some(sql_finding(file, line.max(1), &text, relation))
}

pub fn star_findings(
    file: &str,
    stars: &[SqlStarProjectionFact],
    kind: &str,
    verb: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for star in stars {
        if opts.allows_whole_row(star.within_function.as_deref()) {
            continue;
        }
        let Some(text) = message(kind, verb, star, opts, catalog) else {
            continue;
        };
        findings.push(sql_finding(file, star.line.max(1), &text, &star.relation));
    }
    findings
}

pub(super) fn message(
    kind: &str,
    verb: &str,
    star: &SqlStarProjectionFact,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Option<String> {
    relation_message(kind, verb, &star.relation, opts, catalog)
}

pub(super) fn matches_configured_relation(configured: &str, relation: &str) -> bool {
    if configured.eq_ignore_ascii_case(relation) {
        return true;
    }
    let normalized = parse_relation_identity(configured);
    let configured_parts = split_relation_parts(normalized.as_deref().unwrap_or(configured));
    let relation_parts = split_relation_parts(relation);
    !configured_parts.is_empty()
        && configured_parts.len() == relation_parts.len()
        && configured_parts
            .iter()
            .zip(&relation_parts)
            .all(|(a, b)| a.eq_ignore_ascii_case(b))
}

fn split_relation_parts(value: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut chars = value.chars().peekable();
    let mut quoted = false;
    while let Some(ch) = chars.next() {
        if ch == '"' {
            if quoted && chars.peek() == Some(&'"') {
                chars.next();
                current.push('"');
            } else {
                quoted = !quoted;
            }
        } else if ch == '.' && !quoted {
            parts.push(std::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    parts.push(current);
    parts
}

pub(super) fn relation_message(
    kind: &str,
    verb: &str,
    relation: &str,
    opts: &StarPolicy,
    catalog: &SchemaCatalog,
) -> Option<String> {
    let listed = opts
        .relations
        .iter()
        .any(|configured| matches_configured_relation(configured, relation));
    if listed {
        return Some(format!(
            "{kind} {verb} all columns of {relation}, which is configured in relations; list the columns the caller uses",
        ));
    }
    let width = relation_width(catalog, relation)?;
    let (min_width, max_width) = width;
    if opts.max_columns == 0 {
        return Some(format!(
            "{kind} {verb} every column of {relation}, including columns added later; list the columns the caller uses",
        ));
    }
    if min_width <= opts.max_columns as usize {
        return None;
    }
    let width = if min_width == max_width {
        format!("all {min_width}")
    } else {
        format!("at least {min_width}")
    };
    Some(format!(
        "{kind} {verb} {width} columns of {relation} (limit {limit}); list the columns the caller uses",
        limit = opts.max_columns
    ))
}

pub(super) fn relation_width(catalog: &SchemaCatalog, relation: &str) -> Option<(usize, usize)> {
    if let Some(columns) = catalog.relation_columns(relation) {
        return Some((columns.len(), columns.len()));
    }
    let builtin = catalog.builtin_relation(relation)?;
    Some((builtin.min_width(), builtin.columns.len()))
}

pub(super) fn width_straddles_limit(min: usize, max: usize, limit: u32) -> bool {
    let limit = limit as usize;
    limit != 0 && min <= limit && limit < max
}

pub fn fragment_uncertainty(
    catalog: &SchemaCatalog,
    relation: &str,
    limit: u32,
    kind: &str,
) -> Option<String> {
    if let Some((min, max)) = relation_width(catalog, relation) {
        return width_straddles_limit(min, max, limit).then(|| {
            format!("unknown-relation-width: {kind} on `{relation}` spans {min} to {max} columns depending on PostgreSQL version")
        });
    }
    catalog
        .view_relation(relation)
        .is_none()
        .then(|| format!("unresolved relation `{relation}` for {kind} in SQL fragment; list explicit columns or make the relation and its output columns statically visible"))
}
