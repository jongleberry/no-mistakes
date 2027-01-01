use super::frame::{helper_program, Frame};
use super::text::{clause_text, hole_text};
use super::{Locator, Shared};
use crate::postgres::{
    Callee, Callees, EmbeddedSqlOptions, ImportedSite, Outcome, RecoveredSql, Ret, SiteKind,
    MAX_CALL_DEPTH,
};
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::dependencies::extract::{
    ExportedBinding, ImportedBinding, ImportedBindingKind,
};
use no_mistakes_core::codebase::ts_source::FileIdMap;
use std::path::PathBuf;

fn sql(text: &str) -> RecoveredSql {
    RecoveredSql {
        invocations: Default::default(),
        sql: text.to_string(),
        line: 1,
        positions: Vec::new(),
        origins: vec![0; text.len()],
    }
}

#[test]
fn hole_text_accepts_a_builder_suffix_and_a_sql_return() {
    let suffix = sql(" AND account_id = $1");
    let appended = Outcome {
        ret: Ret::Param(0),
        suffixes: vec![(0, Some(suffix.clone()))],
    };
    assert_eq!(hole_text(appended, Some(0), false).unwrap().sql, suffix.sql);
    let mismatched = Outcome {
        ret: Ret::Void,
        suffixes: Vec::new(),
    };
    assert!(hole_text(mismatched, Some(0), true).is_none());
    let built = Outcome {
        ret: Ret::Sql(sql("SELECT 1")),
        suffixes: Vec::new(),
    };
    assert_eq!(hole_text(built, None, true).unwrap().sql, "SELECT 1");
    let other = Outcome {
        ret: Ret::Void,
        suffixes: Vec::new(),
    };
    assert!(hole_text(other, None, true).is_none());
}

#[test]
fn plain_clause_requires_a_source_mapped_string() {
    let mapped = Outcome {
        ret: Ret::Str("orders".into(), Some(sql("orders"))),
        suffixes: Vec::new(),
    };
    assert_eq!(
        clause_text(mapped, SiteKind::PlainClause).unwrap().sql,
        "orders"
    );
    let multiline = Outcome {
        ret: Ret::Str("orders\r\n".into(), Some(sql("orders\r\n"))),
        suffixes: Vec::new(),
    };
    assert!(clause_text(multiline, SiteKind::ParameterizedMember).is_none());
    for ret in [
        Ret::Str("orders".into(), None),
        Ret::Str("orders".into(), Some(sql("accounts"))),
        Ret::Str("orders\0".into(), Some(sql("orders\0"))),
        Ret::Sql(sql("orders")),
    ] {
        assert!(clause_text(
            Outcome {
                ret,
                suffixes: Vec::new()
            },
            SiteKind::PlainClause
        )
        .is_none());
    }
}

#[test]
fn missing_modules_and_void_programs_fail_closed() {
    let path = PathBuf::from("/mod.mts");
    let mut files = FileIdMap::default();
    files.insert(path.clone(), CheckFileFacts::default());
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let bindings =
        crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(&files);
    let locator = Locator::new(&bindings, |_specifier: &str, _from: &std::path::Path| {
        Option::<PathBuf>::None
    });
    let mut shared = Shared::new(&files, locator);
    assert!(shared
        .find(std::path::Path::new("/missing.mts"), "h", None)
        .is_none());
    assert!(helper_program(&shared, &options, std::path::Path::new("/missing.mts"), "h").is_none());
    assert!(helper_program(&shared, &options, &path, "h").is_none());
    shared.cache.insert(
        (
            0,
            path.clone(),
            path.clone(),
            "h".to_string(),
            Vec::new(),
            true,
        ),
        (
            Some(vec![Outcome {
                ret: Ret::Void,
                suffixes: Vec::new(),
            }]),
            Default::default(),
            false,
        ),
    );
    let site = ImportedSite {
        local: "h".to_string(),
        member: None,
        kind: crate::postgres::embedded::helpers::SiteKind::Sql,
        args: Vec::new(),
        value_used: true,
        line: 1,
        constant: None,
        given: Vec::new(),
    };
    assert!(shared.fill(0, &options, &path, &site).is_none());
    let repeated = sql("SELECT 1");
    shared.cache.insert(
        (
            0,
            path.clone(),
            path.clone(),
            "dup".to_string(),
            Vec::new(),
            true,
        ),
        (
            Some(vec![
                Outcome {
                    ret: Ret::Str("SELECT 1".to_string(), Some(repeated.clone())),
                    suffixes: Vec::new(),
                },
                Outcome {
                    ret: Ret::Str("SELECT 1".to_string(), Some(repeated)),
                    suffixes: Vec::new(),
                },
            ]),
            Default::default(),
            false,
        ),
    );
    let duplicate = ImportedSite {
        local: "dup".to_string(),
        ..site
    };
    let filled = shared.fill(0, &options, &path, &duplicate).unwrap();
    assert_eq!(filled.texts.len(), 1);
    assert!(filled.contributes_sql);
    // A proven throw has no replacement SQL. It must not become an empty
    // imported-hole variant in the public extraction result.
    shared.cache.insert(
        (
            0,
            path.clone(),
            path.clone(),
            "abrupt".to_string(),
            Vec::new(),
            true,
        ),
        (Some(Vec::new()), Default::default(), false),
    );
    let abrupt = ImportedSite {
        local: "abrupt".to_string(),
        ..duplicate
    };
    assert!(shared.fill(0, &options, &path, &abrupt).is_none());
}

#[path = "program_tests/frame.rs"]
mod frame_tests;
#[path = "program_tests/projection.rs"]
mod projection;
