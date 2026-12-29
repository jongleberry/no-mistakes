use crate::codebase::rules::disable_directive_audit::known_rule;
use crate::codebase::rules::filesystem_dispatch::FILESYSTEM_RULE_IDS;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn declaration_regex() -> regex::Regex {
    regex::Regex::new(r#"pub const (?:[A-Z_]*RULE_ID): &str =\s*"([^"]+)";"#).unwrap()
}

fn collect_public_module_declarations(
    directory: &std::path::Path,
    inventory: &str,
    declarations: &regex::Regex,
    declared: &mut BTreeSet<String>,
    recurse: bool,
) {
    for item in syn::parse_file(inventory).unwrap().items {
        let syn::Item::Mod(module) = item else {
            continue;
        };
        if !matches!(module.vis, syn::Visibility::Public(_)) || module.content.is_some() {
            continue;
        }
        let path = module_path(directory, &module);
        let source = std::fs::read_to_string(&path).unwrap();
        for declaration in declarations.captures_iter(&source) {
            declared.insert(declaration[1].to_owned());
        }
        if recurse {
            let child_dir = if path.file_name().is_some_and(|name| name == "mod.rs") {
                path.parent().unwrap().to_path_buf()
            } else {
                path.with_extension("")
            };
            collect_public_module_declarations(&child_dir, &source, declarations, declared, true);
        }
    }
}

fn declared_rule_inventory() -> BTreeSet<String> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let directory = manifest.join("../no-mistakes/src/codebase/rules");
    let declarations = declaration_regex();
    let includes = regex::Regex::new(r#"(?m)^include!\("([^"]+)"\);"#).unwrap();
    let core_mod = include_str!("../../../../no-mistakes/src/codebase/rules/mod.rs");
    let mut inventory = String::from(core_mod);
    for include in includes.captures_iter(core_mod) {
        inventory.push('\n');
        inventory.push_str(&std::fs::read_to_string(directory.join(&include[1])).unwrap());
    }
    let mut declared = BTreeSet::new();
    collect_public_module_declarations(&directory, &inventory, &declarations, &mut declared, false);
    for (directory, recurse) in [
        (manifest.join("../no-mistakes-postgres-rules/src"), false),
        (manifest.join("../no-mistakes-rules-actions/src"), true),
        (manifest.join("../no-mistakes-rules-testing/src"), true),
        (manifest.join("../no-mistakes-rules-quality/src"), true),
    ] {
        let inventory = std::fs::read_to_string(directory.join("lib.rs")).unwrap();
        collect_public_module_declarations(
            &directory,
            &inventory,
            &declarations,
            &mut declared,
            recurse,
        );
    }
    let actions = include_str!("../../../../no-mistakes-actions-engine/src/ids.rs");
    let testing = include_str!("../../../../no-mistakes-testing-engine/src/ids.rs");
    let ids = regex::Regex::new(r#"pub const [A-Z_]+: &str =\s*"([^"]+)";"#).unwrap();
    declared.extend(ids.captures_iter(actions).map(|row| row[1].to_owned()));
    declared.extend(ids.captures_iter(testing).map(|row| row[1].to_owned()));
    let rust_source_rules = manifest.join("../no-mistakes-rules-quality/src/rust_source");
    for filename in ["inline_allows.rs", "max_lines.rs", "test_items.rs"] {
        let source = std::fs::read_to_string(rust_source_rules.join(filename)).unwrap();
        declared.extend(
            declarations
                .captures_iter(&source)
                .map(|row| row[1].to_owned()),
        );
    }
    declared
}

#[test]
fn known_catalog_covers_every_declared_rule_and_registered_executor_rule() {
    let declared = declared_rule_inventory();
    assert!(
        !declared.is_empty(),
        "the rule declaration inventory must not become empty"
    );
    // These independent dispatch registries bound how small the declaration
    // scan may become; the floor grows as more registered rules are added.
    let registered: BTreeSet<_> = FILESYSTEM_RULE_IDS
        .iter()
        .chain(no_mistakes_rule_kernel::config::rules::postgres_executors::RULE_IDS)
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
        crate::codebase::rules::package_json_export_target_prefix::RULE_ID,
        crate::codebase::rules::csp_allowed_origins::RULE_ID,
        crate::codebase::rules::github_actions_pinned_hash::RULE_ID,
        crate::codebase::rules::postgres_constraint_validate::RULE_ID,
        crate::codebase::rules::RUST_MAX_LINES_PER_FILE,
        crate::codebase::rules::RUST_NO_INLINE_ALLOWS,
        crate::codebase::rules::RUST_NO_INLINE_TESTS,
        crate::codebase::rules::BASH_EMPTY_ARRAY_NOUNSET,
        crate::codebase::rules::ZSH_READONLY_PARAMETER,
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
        include_str!("../../../../no-mistakes/src/playwright/rules.rs"),
        include_str!("../../../../no-mistakes/src/codebase/unique_exports.rs")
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

#[test]
fn moved_actions_rules_stay_in_declaration_inventory() {
    let core_adapter =
        include_str!("../../../../no-mistakes/src/codebase/rules/github_actions_pinned_hash.rs");
    assert!(
        !declaration_regex().is_match(core_adapter),
        "core adapter must re-export RULE_ID instead of declaring a second copy"
    );
    let declared = declared_rule_inventory();
    for rule in [
        crate::codebase::rules::github_actions_pinned_hash::RULE_ID,
        crate::codebase::rules::github_actions_checkout_credentials::RULE_ID,
        crate::codebase::rules::github_actions_step_timeouts::RULE_ID,
        crate::codebase::rules::github_actions_action_timeout_pair::RULE_ID,
        crate::codebase::rules::BASH_EMPTY_ARRAY_NOUNSET,
        crate::codebase::rules::ZSH_READONLY_PARAMETER,
    ] {
        assert!(
            declared.contains(rule),
            "moved actions rule `{rule}` is missing from declaration inventory"
        );
    }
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
