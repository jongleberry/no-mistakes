use super::*;
use crate::postgres_conflict_ordering::tests::{config, fixture};
use no_mistakes_core::codebase::postgres::prepare_rule_sql_facts;
use std::sync::Arc;

#[test]
fn missing_prepared_conflict_locations_return_contextual_errors() {
    let variant_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-conflict-ordering/variants/one-bad");
    let cte_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-sql-verdicts/fixture/consumer-cte-conflict");
    for (root, name, variants, missing_conflict) in [
        (
            fixture("pass-canonical-order"),
            "src/insert.ts",
            false,
            true,
        ),
        (
            fixture("pass-canonical-order"),
            "src/select.ts",
            false,
            false,
        ),
        (variant_root, "src/query.ts", true, true),
        // Missing locations must not hide an INSERT behind its outer SELECT.
        (cte_root, "src/query.ts", false, true),
    ] {
        let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
        let query = root.join(name);
        let files = [query.clone(), root.join("schema.json")];
        let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
        let config = config();
        let mut facts =
            prepare_rule_sql_facts(&root, &files, Arc::clone(&sources), &config, &[RULE_ID])
                .unwrap();
        let compiled = super::super::compile_options(&super::super::Options {
            schema_catalog_path: "schema.json".into(),
            import_specifier: "@example/db".into(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            facts
                .embedded_sql(&query, &compiled.embedded)
                .unwrap()
                .calls
                .iter()
                .any(|call| !call.variants.is_empty()),
            variants
        );
        // Simulate an incomplete prepared projection without re-reading or parsing.
        let embedded = &mut facts.postgres_mut().embedded;
        let mut entry = embedded.get(&query, &compiled.embedded).unwrap().clone();
        for statement in Arc::make_mut(entry.as_mut().unwrap()) {
            statement.variant_locations = None;
        }
        embedded.insert(&query, &compiled.embedded, entry);
        let reads = sources.physical_read_count();
        let result = scan_with_sources(&root, &compiled, &[query], &sources, &facts);
        assert_eq!(sources.physical_read_count(), reads);
        if !missing_conflict {
            assert!(result.unwrap().0.is_empty());
            continue;
        }
        let error = result.expect_err("missing locations must fail closed instead of panicking");
        let message = format!("{error:#}");
        assert!(
            message.contains(if variants {
                "prepared SQL variant facts are missing"
            } else {
                "prepared SQL facts are missing"
            }),
            "{message}"
        );
        assert!(message.contains(name), "{message}");
    }
}
