//! Executes lowered helper programs from saved fixtures.

use super::exec::{run, Callee, Callees, Outcome, Ret, MAX_CALL_DEPTH};
use super::Program;
use crate::embedded::helpers::SiteArg;
use crate::embedded::{
    extract_embedded_sql_from_source, EmbeddedSqlFileFacts, EmbeddedSqlOptions,
    INTERNAL_PLACEHOLDER,
};
use crate::fx::FxHashMap;
use std::path::PathBuf;
use std::sync::Arc;

#[path = "tests/lowering.rs"]
mod lowering;
#[path = "tests/nested_append.rs"]
mod nested_append;
#[path = "tests/raw_sql.rs"]
mod raw_sql;
#[path = "tests/recovery.rs"]
mod recovery;
#[path = "tests/scalar_records.rs"]
mod scalar_records;
#[path = "tests/values.rs"]
mod values;

pub(super) type Programs = FxHashMap<String, Arc<Program>>;

pub(super) fn load(name: &str) -> Programs {
    load_facts(name).exported_programs
}

pub(super) fn load_facts(name: &str) -> EmbeddedSqlFileFacts {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded/programs")
        .join(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
            crate::embedded::TrustedSqlTag {
                module: "@example/db".into(),
                name: "sql".into(),
            },
        ]),
    )
}

/// Resolves callees among the programs of one module, like a projection
/// that never leaves the module.
struct Module<'a> {
    programs: &'a Programs,
    depth: u8,
}

impl Callees for Module<'_> {
    fn call(&mut self, name: &str, args: &[SiteArg], strict: bool) -> Callee {
        if self.depth >= MAX_CALL_DEPTH {
            return Callee::Failed;
        }
        let Some(program) = self.programs.get(name) else {
            return Callee::Unresolved;
        };
        let mut child = Module {
            programs: self.programs,
            depth: self.depth + 1,
        };
        match run(program, args, None, &mut child, strict) {
            Some(outcomes) => Callee::Done(outcomes),
            None => Callee::Failed,
        }
    }

    fn keeps_builders(&mut self, name: &str, args: &[super::CallArg]) -> bool {
        self.programs
            .get(name)
            .is_some_and(|program| program.keeps_builders_with(args))
    }
}

pub(super) fn lit(text: &str) -> SiteArg {
    SiteArg::Literal(text.into())
}

pub(super) fn object(props: &[(&str, SiteArg)]) -> SiteArg {
    SiteArg::Object(
        props
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect(),
    )
}

fn published(text: &str) -> String {
    text.replace(INTERNAL_PLACEHOLDER, "$")
        .replace(crate::embedded::placeholders::INTERNAL_BIND, "$")
}

fn render(outcome: &Outcome) -> String {
    let ret = match &outcome.ret {
        Ret::Void => "void".to_string(),
        Ret::Str(value, _) => format!("str:{value}"),
        Ret::Sql(text) => format!("sql:{}", published(&text.sql)),
        Ret::Held(params) => format!("held{params:?}"),
        Ret::TextObj(text, None) => format!("textobj:{}", published(&text.sql)),
        Ret::TextObj(text, Some(held)) => {
            format!("textobj:{} held{held:?}", published(&text.sql))
        }
        Ret::Param(index) => format!("param{index}"),
    };
    let suffixes: Vec<String> = outcome
        .suffixes
        .iter()
        .map(|(index, text)| match text {
            Some(text) => format!("+{index}:{}", published(&text.sql)),
            None => format!("+{index}:lost"),
        })
        .collect();
    format!("{ret}{}", suffixes.join(""))
}

/// Every alternative outcome of `name(args)`, rendered; `None` when it fails
/// or when the function never lowered to a program.
pub(super) fn exec(programs: &Programs, name: &str, args: &[SiteArg]) -> Option<Vec<String>> {
    exec_as(programs, name, args, true).or_else(|| exec_as(programs, name, args, false))
}

pub(super) fn exec_as(
    programs: &Programs,
    name: &str,
    args: &[SiteArg],
    strict: bool,
) -> Option<Vec<String>> {
    let program = programs.get(name)?;
    let mut module = Module { programs, depth: 0 };
    let outcomes = run(program, args, None, &mut module, strict)?;
    Some(outcomes.iter().map(render).collect())
}

pub(super) fn one(programs: &Programs, name: &str, args: &[SiteArg]) -> String {
    let mut rendered = exec(programs, name, args).unwrap_or_else(|| panic!("{name} failed"));
    assert_eq!(rendered.len(), 1, "{name}: {rendered:?}");
    rendered.remove(0)
}

pub(super) fn fails(programs: &Programs, name: &str, args: &[SiteArg]) {
    assert_eq!(
        exec(programs, name, args),
        None,
        "{name} should fail closed"
    );
}

fn throws(programs: &Programs, name: &str, args: &[SiteArg]) {
    assert_eq!(
        exec(programs, name, args),
        Some(Vec::new()),
        "{name} should have no returning path"
    );
}

#[path = "tests/coverage_gap.rs"]
mod coverage_gap;
#[path = "switch_boundary_fixture_tests.rs"]
mod switch_boundary_fixture_tests;

#[path = "tests_cases/part1.rs"]
mod part1;

#[path = "tests_cases/part2.rs"]
mod part2;

#[path = "tests_cases/part3.rs"]
mod part3;

#[test]
fn optional_filter_positions_follow_each_branch() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/issue-11591/query.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@data-stores/psql", &[]),
    );
    let mut texts = exec_as(&facts.exported_programs, "build", &[SiteArg::Scalar], true).unwrap();
    texts.sort();
    assert_eq!(
        texts,
        [
            "textobj:SELECT id FROM foo WHERE x = $1 ",
            "textobj:SELECT id FROM foo WHERE x = $1 AND id = $2::uuid",
            "textobj:SELECT id FROM foo WHERE x = $1 AND id = $2::uuid AND other = $3::uuid",
            "textobj:SELECT id FROM foo WHERE x = $1 AND other = $2::uuid",
        ]
    );
}

#[test]
fn optional_filter_requires_the_paired_bind() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/issue-11591-guards/query.mts");
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    for name in ["changedPosition", "mismatched", "interpolated"] {
        fails(&facts.exported_programs, name, &[SiteArg::Scalar]);
    }
}
