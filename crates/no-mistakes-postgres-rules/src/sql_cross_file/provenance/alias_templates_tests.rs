use super::alias_templates::DetachedTemplateBinds;
use super::{Bindings, Provenance};
use crate::sql_cross_file::fixtures::{CheckFactMap, CheckFileFacts};

use crate::sql_cross_file::fixtures::collect_ts_facts;
use crate::sql_cross_file::SqlCall;
use no_mistakes_postgres_engine::EmbeddedSqlCall;
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn immutable_template_aliases_keep_bind_pairing_and_scoped_builder_identity() {
    let root =
        crate::sql_cross_file::fixtures::rule_fixture_root("postgres-no-unbounded-sql-identifier");
    let file = root.join("issue-3525/unit/query.ts");
    let collected = collect_ts_facts(std::slice::from_ref(&file));
    let mut facts = CheckFactMap::default();
    facts.files.push(file.clone());
    facts.ts.insert(
        file.clone(),
        Arc::new(CheckFileFacts {
            ts: Arc::new(collected[&file].clone()),
            ..Default::default()
        }),
    );
    let bindings = Bindings::new(&facts);
    let mut proof = DetachedTemplateBinds::new(&bindings);
    let calls = &facts.get_ts_facts(&file).unwrap().value_flow.calls;
    let found: BTreeMap<_, _> = calls
        .iter()
        .filter(|call| call.source_callee.starts_with("read"))
        .map(|call| {
            let embedded = EmbeddedSqlCall::default();
            let source = proof.detached(&SqlCall {
                file: file.clone(),
                span: (call.offset, call.end),
                call: &embedded,
            });
            let name = source.map(|source| {
                let Provenance::Reference { name, members, .. } = source else {
                    panic!("expected local builder");
                };
                assert_eq!(members, ["text"]);
                name
            });
            (call.source_callee.as_str(), name)
        })
        .collect();
    let repeated = calls
        .iter()
        .find(|call| call.source_callee == "readMissing")
        .unwrap();
    assert!(proof
        .detached(&SqlCall {
            file: file.clone(),
            span: (repeated.offset, repeated.end),
            call: &EmbeddedSqlCall::default(),
        })
        .is_some());
    assert_eq!(
        found,
        BTreeMap::from([
            ("readMissing", Some("q".into())),
            ("readMatched", None),
            ("readOptions", None),
            ("readValuesAlias", None),
            ("readLaterSpread", None),
            ("readEarlySpread", Some("q".into())),
            ("readWrong", Some("q".into())),
            ("readMulti", Some("q".into())),
            ("readBuilderAlias", None),
            ("readFree", None),
            ("readDirect", None),
            ("readConstant", Some("literal".into())),
            ("readMutable", None),
            ("readCycle", None),
            ("readAbsent", None),
            ("readShadow", Some("q".into())),
            ("readMutation", None),
            ("readAliasWrite", None),
            ("readAliasCall", None),
            ("readEscape", None),
            ("readWrappedEscape", None),
            ("readMemberReads", Some("q".into())),
            ("readExported", None),
            ("readExportedAlias", None),
            ("readExportedObject", None),
            ("readReturned", None),
            ("readOpaqueProjection", None),
            ("readWrongProjection", None),
            ("readObjectBuilder", None),
            ("readNonmemberValues", Some("q".into())),
            ("readAwaitedEscape", None),
            ("readConditionalEscape", None),
        ])
    );
}
