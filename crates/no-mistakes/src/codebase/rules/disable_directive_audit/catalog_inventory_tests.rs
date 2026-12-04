use super::{known_rules::known_rule, *};

#[test]
fn known_catalog_covers_every_declared_rule_and_registered_executor_rule() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/codebase/rules");
    let declarations =
        regex::Regex::new(r#"pub const (?:[A-Z_]*RULE_ID): &str =\s*"([^"]+)";"#).unwrap();
    let includes = regex::Regex::new(r#"(?m)^include!\("([^"]+)"\);"#).unwrap();
    let mut inventory = String::from(include_str!("../mod.rs"));
    for include in includes.captures_iter(include_str!("../mod.rs")) {
        inventory.push('\n');
        inventory.push_str(&std::fs::read_to_string(directory.join(&include[1])).unwrap());
    }
    let mut declared = BTreeSet::new();
    let postgres_rules =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../no-mistakes-postgres-rules/src");
    let postgres_inventory = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../no-mistakes-postgres-rules/src/lib.rs"
    ));
    for (directory, inventory) in [
        (directory, inventory.as_str()),
        (postgres_rules, postgres_inventory),
    ] {
        for item in syn::parse_file(inventory).unwrap().items {
            let syn::Item::Mod(module) = item else {
                continue;
            };
            if !matches!(module.vis, syn::Visibility::Public(_)) || module.content.is_some() {
                continue;
            }
            let source = std::fs::read_to_string(module_path(&directory, &module)).unwrap();
            for declaration in declarations.captures_iter(&source) {
                declared.insert(declaration[1].to_owned());
            }
        }
    }
    let rust_source_rules = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../no-mistakes-rules-quality/src/rust_source");
    for filename in ["inline_allows.rs", "max_lines.rs", "test_items.rs"] {
        let source = std::fs::read_to_string(rust_source_rules.join(filename)).unwrap();
        declared.extend(
            declarations
                .captures_iter(&source)
                .map(|row| row[1].to_owned()),
        );
    }
    assert!(
        !declared.is_empty(),
        "the rule declaration inventory must not become empty"
    );
    // These independent dispatch registries bound how small the declaration
    // scan may become; the floor grows as more registered rules are added.
    let registered: BTreeSet<_> = super::super::filesystem_dispatch::FILESYSTEM_RULE_IDS
        .iter()
        .chain(crate::config::v2::schema::postgres_executors::RULE_IDS)
        .copied()
        .collect();
    assert!(
        declared.len() >= registered.len(),
        "declaration inventory has {} rules, below the registered-rule floor {}",
        declared.len(),
        registered.len()
    );
    // Independent sentinels keep a partial declaration scan from passing just
    // because one unrelated rule still matches the extraction expression.
    for rule in [
        crate::codebase::rules::agents_md_max_size::RULE_ID,
        crate::codebase::rules::postgres_constraint_validate::RULE_ID,
        crate::codebase::rules::RUST_MAX_LINES_PER_FILE,
        crate::codebase::rules::RUST_NO_INLINE_ALLOWS,
        crate::codebase::rules::RUST_NO_INLINE_TESTS,
    ] {
        assert!(
            declared.contains(rule),
            "declaration inventory lost `{rule}`"
        );
    }
    for rule in declared
        .iter()
        .map(String::as_str)
        .chain(registered.iter().copied())
    {
        assert!(
            known_rule(rule),
            "registered rule `{rule}` is missing from the suppression catalog"
        );
    }
    let domain_declarations =
        regex::Regex::new(r#"pub const [A-Z_]+: &str =\s*"([^"]+)";"#).unwrap();
    for declaration in domain_declarations.captures_iter(concat!(
        include_str!("../../../playwright/rules.rs"),
        include_str!("../../unique_exports.rs")
    )) {
        assert!(
            known_rule(&declaration[1]),
            "domain rule `{}` is missing from the suppression catalog",
            &declaration[1]
        );
    }
    // Aggregate adapters emit these names without a public RULE_ID constant.
    for rule in [
        "assert-no-fetch",
        "queues-check",
        "unused-disable-directive",
        "invalid-disable-directive",
    ] {
        assert!(known_rule(rule));
    }
    assert!(!known_rule("typo-configured-as-a-rule"));
}

fn module_path(directory: &std::path::Path, module: &syn::ItemMod) -> PathBuf {
    for attr in &module.attrs {
        if attr.path().is_ident("path") {
            let name_value = attr.meta.require_name_value().unwrap();
            let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(path),
                ..
            }) = &name_value.value
            else {
                panic!("expected a string path for {}", module.ident);
            };
            return directory.join(path.value());
        }
    }
    let name = &module.ident;
    let leaf = directory.join(format!("{name}.rs"));
    if leaf.is_file() {
        leaf
    } else {
        directory.join(name.to_string()).join("mod.rs")
    }
}
