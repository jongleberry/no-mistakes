use super::rule_docs_helpers::{read, repo_root, rule_ids_from_source};

fn postgres_reference(root: &std::path::Path, rule: &str) -> String {
    read(&root.join(format!(
        "plugins/no-mistakes/skills/no-mistakes/references/rules/{rule}.md"
    )))
}

#[test]
fn column_check_constraints_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::POSTGRES_COLUMN_CHECK_CONSTRAINTS;
    assert_eq!(rule, "postgres-column-check-constraints");
    assert!(rule_ids_from_source(&repo_root()).contains(rule));
    let body = postgres_reference(&repo_root(), rule);
    for option in [
        "schemaCatalogPath",
        "columns:",
        "pattern:",
        "types:",
        "require:",
        "severity: advisory",
        "allow:",
        "reason:",
    ] {
        assert!(body.contains(option), "missing {option}");
    }
}

#[test]
fn postgres_relational_storage_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::POSTGRES_RELATIONAL_STORAGE;
    assert_eq!(rule, "postgres-relational-storage");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = postgres_reference(&root, rule);
    for phrase in [
        "schemaCatalogPath",
        "allowedTypes",
        "encodedIdTypes",
        "aliases",
        "opaqueIds",
        "opaqueJson",
        "reason",
        "no-mistakes-disable-file",
        "no-mistakes-disable-line",
        "no-mistakes-disable-next-line",
        "CHECK",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/node-api/postgres-catalog.md",
        "docs/feature-parity.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn postgres_polymorphic_target_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::POSTGRES_POLYMORPHIC_TARGET;
    assert_eq!(rule, "postgres-polymorphic-target");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = postgres_reference(&root, rule);
    for phrase in [
        "schemaCatalogPath",
        "typeSuffix",
        "idSuffix",
        "allow",
        "reason",
        "no-mistakes-disable-file",
        "no-mistakes-disable-line",
        "no-mistakes-disable-next-line",
        "CHECK",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/node-api/postgres-catalog.md",
        "docs/feature-parity.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn postgres_no_duplicate_keyed_lookups_is_documented() {
    let rule = no_mistakes::codebase::rules::POSTGRES_NO_DUPLICATE_KEYED_LOOKUPS;
    assert_eq!(rule, "postgres-no-duplicate-keyed-lookups");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = postgres_reference(&root, rule);
    for phrase in [
        "off by default",
        "sqlInclude",
        "unanalyzable",
        "## Valid example",
        "## Counterexample",
        "## Fix",
        "## Suppression",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}

#[test]
fn postgres_indexed_predicates_inventory() {
    let root = repo_root();
    let rule = no_mistakes::codebase::rules::POSTGRES_INDEXED_PREDICATES;
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = postgres_reference(&root, rule);
    for phrase in [
        "tables",
        "schemaCatalogPath",
        "no-mistakes-disable-next-line",
    ] {
        assert!(body.contains(phrase));
    }
}
