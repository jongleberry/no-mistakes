use super::{Frame, Shared};
use crate::postgres::check_analysis::relative_scope::imported_sql::{
    locate::Locator,
    tests::{prepared_in, variant_root},
};
use crate::postgres::{Callee, Callees, EmbeddedSqlOptions, SiteArg};
use crate::CheckFileFactsPostgresExt as _;
use std::path::Path;

/// A failure read from the cache still says whether the helper may change SQL.
#[test]
fn a_cached_failure_answers_like_the_first_one() {
    let root = variant_root("../../postgres-lock-inventory/fixture/imported-fragments");
    let options = EmbeddedSqlOptions::configured("@example/db", &[]);
    let files = prepared_in(&root, &["mts"], options.clone());
    let path = root.join("src/statement-helpers.mts");
    let bindings =
        crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(&files);
    let mut shared = Shared::new(&files, Locator::new(&bindings, |_: &str, _: &Path| None));
    let mut frame = Frame::new(&mut shared, 0, &options, &path);
    for (strict, cached) in [(true, 2), (true, 2), (false, 4), (false, 4)] {
        // `checkLabel` and `printTail` have no program, so they are not cached.
        for name in ["checkKind", "checkLabel"] {
            let answer = frame.call(name, &[SiteArg::Null], strict);
            assert!(matches!(answer, Callee::Silent), "{name}");
        }
        for name in ["addLock", "printTail", "absent"] {
            let answer = frame.call(name, &[SiteArg::Null], strict);
            assert!(matches!(answer, Callee::Unresolved), "{name}");
        }
        assert_eq!(frame.shared.cache.len(), cached);
    }
}

#[test]
fn fixed_text_with_a_placeholder_requires_settled_arguments() {
    use crate::postgres::check_analysis::relative_scope::imported_sql::tests::resolver;
    use crate::postgres::TrustedSqlTag;

    let root = variant_root("../../postgres-lock-inventory/fixture/delegated-returns");
    let options = EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
        TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        },
    ]);
    let files = prepared_in(&root, &["mts"], options.clone());
    let calls = Default::default();
    let bindings =
        crate::postgres::check_analysis::relative_scope::imported_sql::locate::BindingFiles(&files);
    let mut shared = Shared::new(&files, Locator::new(&bindings, resolver(&files, &calls)));
    let path = root.join("src/uses.mts");
    let mut frame = Frame::new(&mut shared, 0, &options, &path);
    let wrap = |arg| SiteArg::ImportedCall(("wrap".into(), vec![arg]).into());
    for arg in [
        SiteArg::Imported("ACTIVE_LOCKED".into()),
        SiteArg::Imported("barrelLock".into()),
        SiteArg::ImportedCall(("remoteCall".into(), vec![]).into()),
        SiteArg::Hidden,
        SiteArg::Builder,
    ] {
        assert_eq!(
            frame.resolve_imports(&[wrap(arg)], false).unwrap()[0],
            SiteArg::Hidden
        );
    }
    assert!(matches!(
        frame
            .resolve_imports(&[wrap(SiteArg::Imported("DEFAULT_ID".into()))], false)
            .unwrap()[0],
        SiteArg::Fragment(_)
    ));
}

#[test]
fn formerly_unresolved_scalar_queries_have_recovered_sql() {
    use crate::postgres::check_analysis::relative_scope::imported_sql::{project, tests::resolver};
    use crate::postgres::TrustedSqlTag;
    let options = EmbeddedSqlOptions::configured("@example/db", &[]).with_trusted_sql_tags(&[
        TrustedSqlTag {
            module: "@example/db".into(),
            name: "sql".into(),
        },
    ]);
    for (fixture, lines, prefix) in [
        (
            "helper-argument-matrix",
            &[245, 246][..],
            "SELECT id FROM members WHERE ",
        ),
        (
            "delegated-returns",
            &[92, 93, 94][..],
            "SELECT id FROM members WHERE a = ",
        ),
    ] {
        let root = variant_root(&format!("../../postgres-lock-inventory/fixture/{fixture}"));
        let mut files = prepared_in(&root, &["mts"], options.clone());
        let calls = Default::default();
        let resolve = resolver(&files, &calls);
        project(&mut files, resolve);
        let file = files.get(&root.join("src/uses.mts")).unwrap();
        let queries = &file.postgres().embedded_sql[0].1.calls;
        for line in lines {
            let query = queries.iter().find(|call| call.line == *line).unwrap();
            assert!(!query.is_unanalyzable(), "{query:?}");
            let value = query
                .sql_text
                .as_deref()
                .and_then(|sql| sql.strip_prefix(prefix));
            assert!(
                matches!(value, Some("$1" | "sql_placeholder_1")),
                "{query:?}"
            );
        }
    }
}
