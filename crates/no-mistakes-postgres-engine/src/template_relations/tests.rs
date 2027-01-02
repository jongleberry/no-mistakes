//! Account for every SQL template and append in the saved fixtures.
mod executors;
use super::tags::{Bindings, Trust};
use super::{template_relations_from_program, ParseFailure, TemplateRelationFacts};
use crate::embedded::TrustedSqlTag;
use oxc_allocator::Allocator;
use oxc_ast::{ast, AstKind};
use oxc_semantic::SemanticBuilder;
use oxc_span::{GetSpan, SourceType, Span};
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

fn template_relations(path: &Path, source: &str, tags: &[TrustedSqlTag]) -> TemplateRelationFacts {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let failure = parsed.diagnostics.first().map(|diagnostic| ParseFailure {
        offset: diagnostic
            .labels
            .iter()
            .next()
            .map(|label| label.offset() as usize),
    });
    template_relations_from_program(path, &parsed.program, source, tags, failure)
}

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

/// The names a piece of SQL text puts where a table goes: after `FROM`,
/// `JOIN`, `INTO`, `UPDATE` or `TABLE`, or after a leading comma. Read from the
/// words alone, apart from the parser under test.
fn table_names(text: &str) -> Vec<String> {
    const NOT_NAMES: &[&str] = &["of", "only", "select", "set", "stdin", "table"];
    const SKIPPED: &[&str] = &["exists", "if", "not", "only"];
    let spaced = text.replace("\\n", " ").replace(',', " , ");
    let words: Vec<_> = spaced.split_whitespace().collect();
    let mut names = Vec::new();
    for (index, word) in words.iter().enumerate() {
        let leads = (index == 0 && *word == ",")
            || ["from", "join", "into", "update", "table"]
                .iter()
                .any(|lead| word.eq_ignore_ascii_case(lead));
        let Some(next) = (words[index + 1..].iter())
            .find(|next| !SKIPPED.iter().any(|word| next.eq_ignore_ascii_case(word)))
            .filter(|_| leads)
        else {
            continue;
        };
        let name = next.trim_end_matches([')', ';']);
        let plain = name.starts_with(|first: char| first.is_ascii_alphabetic())
            && name
                .chars()
                .all(|part| part.is_alphanumeric() || part == '_' || part == '.');
        let name = name.rsplit('.').next().unwrap_or(name).to_ascii_lowercase();
        if plain && !NOT_NAMES.contains(&name.as_str()) {
            names.push(name);
        }
    }
    names
}

/// Whether each table `text` names on `span` is a row there, or the span says
/// it was not read.
fn tables_read(facts: &TemplateRelationFacts, source: &str, span: Span, text: &str) -> bool {
    let lines = line(source, span.start)..=line(source, span.end);
    facts.unresolved.iter().any(|row| lines.contains(&row.0))
        || table_names(text).iter().all(|name| {
            (facts.relations.iter())
                .any(|row| lines.contains(&row.line) && row.name.eq_ignore_ascii_case(name))
        })
}

/// What a file says, without the lines it says it on.
fn said(path: &Path, source: &str, tags: &[TrustedSqlTag]) -> Vec<String> {
    let facts = template_relations(path, source, tags);
    let mut said: Vec<_> = (facts.relations.iter())
        .map(|row| format!("{:?} {:?} {}", row.access, row.schema, row.name))
        .chain(facts.unresolved.iter().map(|row| row.1.code().to_string()))
        .chain(facts.qualifiers.iter().map(|row| row.1.clone()))
        .collect();
    said.sort();
    said
}

/// A declaration reads the same wherever its template starts.
#[test]
fn every_split_statement_reads_the_same_in_either_layout() {
    let tags = tags();
    let mut moved = 0;
    let spaced = regex::Regex::new(r"=\s+sql`").unwrap();
    for (name, path) in files() {
        let source = std::fs::read_to_string(&path).unwrap();
        if !source.contains(".append(") {
            continue;
        }
        let one_line = spaced.replace_all(&source, "= sql`").into_owned();
        let expected = said(&path, &one_line, &tags);
        for (at, _) in one_line.match_indices("= sql`") {
            let mut next_line = one_line.clone();
            next_line.replace_range(at..at + 2, "=\n    ");
            let line = one_line[..at].lines().count();
            assert_eq!(
                said(&path, &next_line, &tags),
                expected,
                "{name}:{line} with its template on the next line"
            );
            moved += 1;
        }
    }
    assert!(moved > 20, "{moved}");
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
            identifier_helpers: &Default::default(),
            imports: OnceCell::new(),
            writes: Default::default(),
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
                    let text = &source[quasi.span.start as usize + 1..quasi.span.end as usize - 1];
                    if !tables_read(&facts, &source, quasi.span, text) {
                        silent.push((name.clone(), start, "tables"));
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
                    if let Some(ast::Argument::StringLiteral(literal)) = call.arguments.first() {
                        if !tables_read(
                            &facts,
                            &source,
                            literal.span,
                            &no_mistakes_ts_facts::ast::js_literal(literal),
                        ) {
                            let at = line(&source, literal.span.start);
                            silent.push((name.clone(), at, "tables"));
                        }
                    }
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
    // Names that are no table of their own.
    ("comma.ts", "tables", &[19], "a sort list"),
    ("issue-rows.ts", "tables", &[10], "its own CTE"),
    ("names.ts", "tables", &[7, 12, 34], "its own CTE"),
    ("statements.ts", "tables", &[3], "its own CTE"),
    // Interpolations that are one value or one name.
    ("comma.ts", "hole", &[18], "value"),
    ("finishes-name.ts", "hole", &[12], "compared value"),
    ("known.ts", "hole", &[3], "compared value"),
    ("next-line.ts", "hole", &[13, 20], "compared value"),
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
    ("split-statement.ts", "hole", &[3], "compared value"),
    // Templates that name no relation and no column qualifier.
    ("comma.ts", "template", &[18, 19], "values and a sort list"),
    (
        "known.ts",
        "template",
        &[3],
        "condition on an unqualified column",
    ),
    (
        "next-line.ts",
        "template",
        &[13],
        "values; the chain has the rows",
    ),
    (
        "next-line.ts",
        "append",
        &[13],
        "values; the chain has the rows",
    ),
    (
        "next-line.ts",
        "append",
        &[6],
        "its statement is reported on the first line",
    ),
    ("completions.ts", "template", &[4], "conflict target column"),
    (
        "appends.ts",
        "template",
        &[4, 10, 49],
        "its table is appended on a later line",
    ),
    (
        "block-appends.ts",
        "template",
        &[4, 11, 21, 33, 52, 63, 71],
        "a comment or `SELECT 1`; its table is appended",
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
        "names.ts",
        "template",
        &[35],
        "a lock clause names no new table",
    ),
    (
        "finishes-name.ts",
        "template",
        &[3, 10, 12, 15],
        "a number, nothing, a column condition and a select list",
    ),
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
    (
        "appended-fragments.ts",
        "template",
        &[
            6, 12, 18, 24, 31, 36, 39, 44, 48, 54, 59, 62, 74, 75, 80, 81,
        ],
        "an empty fragment or a condition that names no table",
    ),
    (
        "appended-fragments.ts",
        "append",
        &[61, 62, 75, 81],
        "an empty fragment or a condition that names no table",
    ),
    (
        "appended-fragments.ts",
        "hole",
        &[62, 74, 81],
        "a value or a fragment of this file",
    ),
    ("unread-names.ts", "template", &[7, 20], "an action, a type"),
    ("unread-names.ts", "append", &[7, 20], "an action, a type"),
    ("holes.ts", "hole", &[26, 30], "a time zone is one value"),
    // Not a trusted tag.
    ("clean.ts", "template", &[5], "tag from another package"),
    ("holders.ts", "template", &[7, 8], "other member or module"),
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

#[test]
fn overwritten_member_relations_stay_unresolved() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/member-relation.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let tags = ["sql.unsafe", "sql.stable"].map(|name| TrustedSqlTag {
        module: "@example/db".into(),
        name: name.into(),
    });
    let facts = template_relations(&path, &source, &tags);
    assert_eq!(facts.relations.len(), 1);
    assert_eq!(facts.relations.first().unwrap().line, 4);
    assert!(facts
        .unresolved
        .contains(&(3, super::Unresolved::UnknownTag)));
}

#[test]
fn append_candidates() {
    use no_mistakes_postgres_sql::SqlAccess::Read;
    let expected = [
        (2, "config.table".into(), Read),
        (6, "config.items".into(), Read),
    ]
    .into();
    for file in ["bound.ts", "spacing.ts"] {
        let path = crate::test_support::fixture_root("sql-append-candidates").join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let facts = template_relations(&path, &source, &tags());
        assert_eq!(facts.dynamic_relations, expected, "{file}");
    }
}
