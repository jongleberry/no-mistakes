use super::*;
use crate::postgres_no_unbounded_sql_identifier::CheckFactMap;
use crate::postgres_sql_cross_file::{compile, Options};
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::dependencies::extract::GuardKind;
use no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::rules::postgres_sql_cross_file::graph_plan;
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use no_mistakes_core::config::v2::{EffectiveRuleAnalysis, Effort, NoMistakesConfig};
use std::path::PathBuf;
use std::sync::Arc;

fn config() -> NoMistakesConfig {
    serde_yaml::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/issue-3073-guards/.no-mistakes.yml"))).unwrap()
}

#[test]
fn configured_module_validators_demand_and_match_canonical_reexport_targets() {
    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-unbounded-sql-identifier/fixture/issue-3073-guards",
    ));
    let files: Vec<_> = [
        "guarded.ts",
        "unguarded.ts",
        "getters.ts",
        "barrel.ts",
        "validators.ts",
        "other.ts",
    ]
    .iter()
    .map(|name| root.join("src").join(name))
    .collect();
    let config = config();
    let plan = graph_plan(&config).unwrap();
    assert!(plan.calls && plan.imports && plan.effect_selectors);
    let options: Options = config.rules[0].try_rule_options().unwrap();
    let compiled = compile("postgres-no-unbounded-sql-identifier", &options).unwrap();
    let fact_plan = TsFactPlan {
        function_calls: true,
        symbol_references: true,
        value_flow: true,
        source: true,
        ..TsFactPlan::imports()
    };
    let prepared = collect_ts_facts(&files, fact_plan);
    let mut facts = {
        let mut __init = CheckFactMap::default();
        __init.files = files.clone();
        __init.graph_plan = fact_plan;
        __init
    };
    for file in &files {
        let ts = prepared.get(file).unwrap();
        assert!(ts.parse_error.is_none(), "{}", file.display());
        facts.ts.insert(
            file.clone(),
            {
                let mut __init = CheckFileFacts::default();
                __init.ts = Arc::new(ts.clone());
                __init
            }
            .into(),
        );
    }
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan_file_list_and_check_facts(
        &root,
        &tsconfig,
        plan,
        files.clone(),
        &facts,
    )
    .unwrap();
    assert_eq!(
        graph
            .module_export_nodes("./validators", "assertIdentifier")
            .len(),
        1
    );
    for (file, function, callee, expected) in [
        ("guarded.ts", "envAlias", "validate", true),
        ("guarded.ts", "property", "validate", true),
        ("guarded.ts", "property", "validateRemote", true),
        (
            "guarded.ts",
            "namespace",
            "validators.validateIdentifier",
            true,
        ),
        ("guarded.ts", "localBinding", "validate", true),
        ("unguarded.ts", "wrongModule", "assertIdentifier", false),
        ("unguarded.ts", "shadowedModule", "validate", false),
    ] {
        let file = root.join("src").join(file);
        let ts = facts.get_ts_facts(&file).unwrap();
        let owner = ts
            .callable_scope_ids
            .iter()
            .find(|(_, name)| name == function)
            .unwrap()
            .0;
        let guard = ts.value_flow.finite_identifier_guards.iter().find(|guard| {
            guard.context == Some(owner) && matches!(&guard.kind, GuardKind::Assertion { callee: name, argument: 0, .. } if name == callee)
        }).unwrap();
        let GuardKind::Assertion { call, .. } = &guard.kind else {
            unreachable!();
        };
        assert_eq!(
            matches(&graph, &compiled, &file, callee, 0, *call),
            expected,
            "{function}"
        );
    }
    for plan in [
        GraphBuildPlan {
            calls: true,
            imports: true,
            ..Default::default()
        },
        GraphBuildPlan {
            imports: true,
            ..Default::default()
        },
    ] {
        let graph = DepGraph::build_with_plan_file_list_and_check_facts(
            &root,
            &tsconfig,
            plan,
            files.clone(),
            &facts,
        )
        .unwrap();
        assert!(graph
            .module_export_nodes("./validators", "assertIdentifier")
            .is_empty());
    }
}

#[test]
fn disabled_low_and_name_only_validator_options_do_not_demand_module_catalogs() {
    let mut disabled = config();
    disabled.rules[0].enabled = false;
    assert!(graph_plan(&disabled).is_none());
    let mut names = config();
    let validators = &mut names.rules[0].options["identifierValidators"];
    *validators = validators
        .as_sequence()
        .unwrap()
        .filter(|validator| validator.get("module").is_none())
        .cloned()
        .collect();
    assert!(!graph_plan(&names).unwrap().effect_selectors);
    let mut mixed = config();
    mixed.rules[0].resolved_analysis = Some(EffectiveRuleAnalysis {
        effort: Effort::Low,
        ..Default::default()
    });
    mixed
        .rules
        .push(no_mistakes_core::config::v2::schema::RuleDef {
            rule: "postgres-no-mutable-sql-registry".into(),
            scope: Some(no_mistakes_core::config::v2::schema::RuleScope::Repository),
            ..Default::default()
        });
    assert!(!graph_plan(&mixed).unwrap().effect_selectors);
}
