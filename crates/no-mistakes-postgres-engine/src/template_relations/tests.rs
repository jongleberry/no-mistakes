//! The promise of this query, over every saved fixture of it: what it saw and
//! did not read is reported.
use super::tags::{Bindings, Trust};
use super::{template_relations, TemplateRelationFacts};
use crate::embedded::TrustedSqlTag;
use oxc_allocator::Allocator;
use oxc_ast::{ast, AstKind};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};
use std::cell::OnceCell;
use std::path::PathBuf;

fn files() -> Vec<(String, PathBuf)> {
    let mut files: Vec<_> = crate::test_support::sql_relations_fixtures()
        .iter()
        .flat_map(|directory| std::fs::read_dir(directory).unwrap())
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                path,
            )
        })
        .collect();
    files.sort();
    files
}

fn tags() -> Vec<TrustedSqlTag> {
    [("@example/db", "sql"), ("sql-template-strings", "default")]
        .map(|(module, name)| TrustedSqlTag {
            module: module.to_string(),
            name: name.to_string(),
        })
        .to_vec()
}

fn line(source: &str, offset: u32) -> u32 {
    super::units::line(source, offset as usize)
}

/// Whether any row is on a line of `span`.
fn has_row(facts: &TemplateRelationFacts, source: &str, span: Span) -> bool {
    let lines = line(source, span.start)..=line(source, span.end);
    facts.relations.iter().any(|row| lines.contains(&row.line))
        || facts.qualifiers.iter().any(|row| lines.contains(&row.0))
        || facts.unresolved.iter().any(|row| lines.contains(&row.0))
}

#[test]
fn every_template_append_and_interpolation_is_read_reported_or_listed() {
    let tags = tags();
    let mut silent = Vec::new();
    for (name, path) in files() {
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = template_relations(&path, &source, &tags);
        let allocator = Allocator::default();
        let source_type = SourceType::from_path(&path).unwrap();
        let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, source_type);
        if parsed.fatal_error {
            assert!(!facts.unresolved.is_empty(), "{name}: unparsed and silent");
            continue;
        }
        let built = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(&parsed.program);
        let bindings = Bindings {
            semantic: &built.semantic,
            tags: &tags,
            imports: OnceCell::new(),
        };
        for node in built.semantic.nodes().iter() {
            match node.kind() {
                AstKind::TaggedTemplateExpression(tagged) => {
                    let quasi = &tagged.quasi;
                    let start = line(&source, quasi.span.start);
                    if !has_row(&facts, &source, quasi.span) {
                        silent.push((name.clone(), start, "template"));
                    }
                    if bindings.tag(&tagged.tag) != Trust::Trusted {
                        continue;
                    }
                    let lines = start..=line(&source, quasi.span.end);
                    let reported = facts.unresolved.iter().any(|row| lines.contains(&row.0));
                    for hole in &quasi.expressions {
                        if !reported && !bindings.is_fragment(hole, 0) {
                            let at = line(&source, hole.span().start);
                            silent.push((name.clone(), at, "hole"));
                        }
                    }
                }
                AstKind::CallExpression(call) => {
                    let ([argument], Some(_)) = (call.arguments.as_slice(), appended(call)) else {
                        continue;
                    };
                    if !has_row(&facts, &source, argument.span()) {
                        let at = line(&source, argument.span().start);
                        silent.push((name.clone(), at, "append"));
                    }
                }
                _ => {}
            }
        }
    }
    silent.sort();
    silent.dedup();
    check(&silent);
}

/// An `.append` call, found apart from the code under test.
fn appended<'a>(call: &'a ast::CallExpression<'a>) -> Option<&'a ast::Expression<'a>> {
    let member = call.callee.without_parentheses().as_member_expression()?;
    (member.static_property_name()? == "append").then(|| member.object())
}

/// Every fixture template, append and interpolation that rightly has no row of
/// its own, and why.
type Quiet = (&'static str, &'static str, &'static [u32], &'static str);

const QUIET: &[Quiet] = &[
    // Interpolations that are one value or one name.
    ("appends.ts", "hole", &[11], "compared value"),
    ("completions.ts", "hole", &[6, 7, 8], "compared value"),
    ("conditions.ts", "hole", &[23, 24, 25, 26], "compared value"),
    ("conditions.ts", "hole", &[28], "limit value"),
    (
        "conditions.ts",
        "hole",
        &[29, 30, 31],
        "argument or assigned value",
    ),
    ("escapes.ts", "hole", &[4], "compared value"),
    ("forms.ts", "hole", &[52], "inside a comment"),
    (
        "forms.ts",
        "hole",
        &[60],
        "documented limit: a CASE WHEN condition",
    ),
    (
        "forms.ts",
        "hole",
        &[61],
        "documented limit: one item of a select list",
    ),
    ("forms.ts", "hole", &[62], "values of an IN list"),
    ("forms.ts", "hole", &[66], "type name"),
    (
        "fragments.ts",
        "hole",
        &[4, 5, 10, 13, 14, 19, 20, 21],
        "value",
    ),
    ("holes.ts", "hole", &[11, 20], "compared value"),
    ("leading.ts", "hole", &[30, 32, 33], "value"),
    ("split-dynamic.ts", "hole", &[5, 11, 29, 35, 41], "value"),
    // Templates that name no relation and no column qualifier.
    ("completions.ts", "template", &[4], "conflict target column"),
    (
        "appends.ts",
        "template",
        &[4, 10, 49],
        "its table is appended on a later line",
    ),
    (
        "ddl.ts",
        "template",
        &[17, 18],
        "session and transaction statements",
    ),
    (
        "forms.ts",
        "template",
        &[43],
        "condition on an unqualified column",
    ),
    (
        "fragments.ts",
        "template",
        &[10, 13, 14, 17, 18, 20],
        "values, constants or nothing",
    ),
    ("leading.ts", "template", &[30, 33], "values and columns"),
    (
        "leading.ts",
        "template",
        &[31],
        "reads the known fragment on its own line",
    ),
    ("names.ts", "template", &[25], "table function"),
    (
        "issue-rows.ts",
        "template",
        &[10],
        "the only name is its own CTE",
    ),
    (
        "statements.ts",
        "template",
        &[3],
        "the only name is its own CTE",
    ),
    (
        "split-dynamic.ts",
        "template",
        &[5, 11, 29, 35, 41],
        "values; the chain has the rows",
    ),
    (
        "split-dynamic.ts",
        "template",
        &[17],
        "its statement is reported on the first line",
    ),
    (
        "split-dynamic.ts",
        "template",
        &[46],
        "its table is appended on a later line",
    ),
    (
        "split-dynamic.ts",
        "append",
        &[5, 11, 29, 35, 41],
        "values; the chain has the rows",
    ),
    (
        "split-dynamic.ts",
        "append",
        &[17],
        "its statement is reported on the first line",
    ),
    // Not a trusted tag.
    ("clean.ts", "template", &[5], "tag from another package"),
    (
        "holders.ts",
        "template",
        &[7, 8],
        "another member or module",
    ),
    (
        "members.ts",
        "template",
        &[33, 34, 35],
        "another member or module",
    ),
    ("members.ts", "template", &[36, 37], "CSS tags"),
    ("trust.ts", "template", &[20, 26, 47], "local function"),
    ("trust.ts", "template", &[25], "tag from another package"),
    (
        "trust.ts",
        "template",
        &[27, 28, 29],
        "CSS tags and String.raw",
    ),
    // Not an append that can carry SQL.
    ("dom.ts", "append", &[2, 3], "no tag module is imported"),
    (
        "receivers.ts",
        "append",
        &[111, 113],
        "URLSearchParams and an array",
    ),
    ("receivers.ts", "append", &[117], "object argument"),
];

fn check(silent: &[(String, u32, &str)]) {
    let mut listed: Vec<_> = QUIET
        .iter()
        .flat_map(|(file, kind, lines, reason)| {
            assert!(!reason.is_empty());
            lines.iter().map(|line| (file.to_string(), *line, *kind))
        })
        .collect();
    listed.sort();
    let silent: Vec<_> = silent.to_vec();
    let unlisted: Vec<_> = silent.iter().filter(|row| !listed.contains(row)).collect();
    let stale: Vec<_> = listed.iter().filter(|row| !silent.contains(row)).collect();
    assert!(unlisted.is_empty(), "silent and not listed: {unlisted:#?}");
    assert!(stale.is_empty(), "listed but not silent: {stale:#?}");
}
