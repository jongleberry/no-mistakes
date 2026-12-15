use super::*;

fn facts(source: &str) -> ImportFacts {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    extract_import_facts_from_program_with_source(&parsed.program, source)
}

fn facts_with_call_eligibility(source: &str) -> ImportFacts {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    extract_import_facts_with_demands_and_forwarders(
        &parsed.program,
        source,
        ExtractDemands {
            value_flow: true,
            identifier_provenance: true,
            call_eligibility: true,
            ..ExtractDemands::default()
        },
        Default::default(),
    )
}

#[test]
fn paired_static_accessors_keep_distinct_callable_ids() {
    let facts = facts(
        "class Service { static get value() { import('./get.mts'); } static set value(next) { import('./set.mts'); } } function run() { Service.value; Service.value = 1; }",
    );
    let class_id = facts
        .callable_bindings
        .iter()
        .find_map(|(_, binding, id)| (binding == "Service").then_some(*id))
        .expect("Service class identity");
    let getter_id = facts
        .static_getter_callable_ids
        .iter()
        .find_map(|(owner, member, id)| (*owner == class_id && member == "value").then_some(*id))
        .expect("getter identity");
    let setter_id = facts
        .static_setter_callable_ids
        .iter()
        .find_map(|(owner, member, id)| (*owner == class_id && member == "value").then_some(*id))
        .expect("setter identity");

    assert_ne!(getter_id, setter_id);
    assert!(!facts
        .class_member_callable_ids
        .iter()
        .any(|(owner, member, _)| *owner == class_id && member == "value"));
    assert!(facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Service.value"
            && call.invocation == InvocationKind::Get
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));
    assert!(facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Service.value"
            && call.invocation == InvocationKind::Set
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));
}

#[test]
fn static_accessors_keep_kind_specific_collector_maps() {
    let collector = include_str!("../extract_collector.rs");
    assert!(
        collector.contains(
            "static_getter_member_ids: FxHashMap<CallableId, FxHashMap<String, CallableId>>"
        ),
        "static getters must nest by owner so paired accessors keep distinct identities"
    );
    assert!(
        collector.contains(
            "static_setter_member_ids: FxHashMap<CallableId, FxHashMap<String, CallableId>>"
        ),
        "static setters must nest by owner so paired accessors keep distinct identities"
    );
}

#[test]
fn computed_assignment_keys_still_read_static_getters() {
    let facts = facts(
        "class Registry { static get value() {} static set value(next) {} } const target = {}; function run() { target[Registry.value] = 1; }",
    );
    assert!(facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Registry.value"
            && call.invocation == InvocationKind::Get
    }));
    assert!(!facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Registry.value"
            && call.invocation == InvocationKind::Set
    }));
}

#[test]
fn string_computed_static_getter_reads_are_recorded() {
    let facts = facts(
        "class Registry { static get current() { import('./dep.mts'); } } function run() { return Registry['current']; }",
    );
    assert!(facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Registry.current"
            && call.invocation == InvocationKind::Get
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));
}

#[test]
fn dynamic_computed_static_getter_reads_stay_unresolved() {
    let facts = facts(
        "class Registry { static get current() { import('./dep.mts'); } } const name = 'current'; function run() { return Registry[name]; }",
    );
    assert!(!facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Registry.current"
            && call.invocation == InvocationKind::Get
    }));
}

#[test]
fn object_setter_assignment_invokes_the_setter_without_invalidating_it() {
    let facts = facts(
        "const api = { set value(next) { import('./dep.mts'); } }; function run() { api.value = 1; api['value'] = 2; }",
    );
    let setter_calls: Vec<_> = facts
        .function_calls
        .iter()
        .filter(|call| call.caller.as_deref() == Some("run") && call.callee == "api.value")
        .collect();

    assert_eq!(setter_calls.len(), 2);
    assert!(setter_calls.iter().all(|call| {
        call.invocation == InvocationKind::Set
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));
    assert!(facts.imports.iter().any(|import| {
        import.specifier == "./dep.mts" && import.function_scope.as_deref() == Some("api/value")
    }));
}

#[test]
fn object_setter_update_invokes_the_setter_without_invalidating_it() {
    let facts = facts(
        "const api = { set value(next) { import('./dep.mts'); } }; function run() { api.value++; --api.value; }",
    );
    let setter_calls: Vec<_> = facts
        .function_calls
        .iter()
        .filter(|call| call.caller.as_deref() == Some("run") && call.callee == "api.value")
        .collect();

    assert_eq!(setter_calls.len(), 2);
    assert!(setter_calls.iter().all(|call| {
        call.invocation == InvocationKind::Set
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));
}

#[test]
fn object_data_property_writes_invalidate_the_replaced_member() {
    let facts =
        facts("const api = { load() {} }; function run() { api.load = () => {}; api.load(); }");
    assert!(!facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "api.load"
            && call.invocation == InvocationKind::Set
    }));
    assert!(facts.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "api.load"
            && call.target_identity == CallTargetIdentity::Unknown
    }));
}

#[test]
fn getter_calls_and_cross_kind_accessors_stay_unresolved_or_unknown() {
    let getter_call = facts(
        "class Service { static get value() { return () => 1; } } const api = { get g() { return 1; } }; function run() { Service.value(); api.g(); }",
    );
    assert_eq!(
        getter_call
            .unknown_calls
            .iter()
            .filter(|call| {
                call.caller.as_deref() == Some("run") && call.invocation == InvocationKind::Call
            })
            .count(),
        2
    );

    let setter_only =
        facts("class Service { static set value(next) {} } function run() { Service.value; }");
    assert!(!setter_only.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Service.value"
            && call.invocation == InvocationKind::Get
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));

    let getter_only_write = facts(
        "class Service { static get value() { return 1; } } function run() { Service.value = 1; }",
    );
    assert!(!getter_only_write.function_calls.iter().any(|call| {
        call.caller.as_deref() == Some("run")
            && call.callee == "Service.value"
            && call.invocation == InvocationKind::Set
            && call.target_identity == CallTargetIdentity::RepositoryFunction
    }));
}

#[test]
fn object_accessor_callback_arguments_retain_both_accessor_bodies_as_dynamic() {
    let source = "function consume(callbacks) {} consume({ cb: () => 1, get cb() { return () => import('./get.mts'); }, set cb(next) { import('./set.mts'); } });";
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    let facts = extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    );
    assert!(facts.value_flow.callbacks.arguments.values().any(|value| {
        matches!(
            value,
            ValueExpression::OpenObject(_, _, dynamic)
                if dynamic.len() == 2
        )
    }));
}

#[test]
fn ordinary_object_methods_bind_destructured_callbacks() {
    let source = "const {cb} = { cb() { import('./method.mts'); } }; consume(cb);";
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    let facts = extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    );
    assert!(facts
        .value_flow
        .callbacks
        .bindings
        .values()
        .any(|bindings| {
            bindings
                .get("cb")
                .is_some_and(|value| matches!(value, ValueExpression::Callable(_)))
        }));
}

#[test]
fn wrapped_compound_assignment_invokes_inline_getter_and_setter() {
    let facts = facts_with_call_eligibility(
        "function run() { (({ get value() { return 0 }, set value(next) {} })['value'] as number) += 1; }",
    );
    let accessor_calls: Vec<_> = facts
        .value_flow
        .inline_accessor_calls
        .iter()
        .filter(|call| call.caller.as_deref() == Some("run"))
        .collect();

    assert!(accessor_calls
        .iter()
        .any(|call| call.invocation == InvocationKind::Get));
    assert!(accessor_calls
        .iter()
        .any(|call| call.invocation == InvocationKind::Set));
}

#[test]
fn wrapped_write_only_assignment_suppresses_only_the_inline_getter() {
    let facts = facts_with_call_eligibility(
        "function run() { (({ get value() { return 0 }, set value(next) {} })['value'] as number) = 1; }",
    );
    let accessor_calls: Vec<_> = facts
        .value_flow
        .inline_accessor_calls
        .iter()
        .filter(|call| call.caller.as_deref() == Some("run"))
        .collect();

    assert!(!accessor_calls
        .iter()
        .any(|call| call.invocation == InvocationKind::Get));
    assert!(accessor_calls
        .iter()
        .any(|call| call.invocation == InvocationKind::Set));
}

#[test]
fn wrapped_assignment_visits_type_import_annotations() {
    let facts = facts(
        "const state = { value: 0 }; function run(next: number) { (state.value as import('./types.js').Value) = next; }",
    );

    assert!(facts
        .imports
        .iter()
        .any(|import| { import.specifier == "./types.js" && import.kind == ImportKind::Type }));
}

#[test]
fn static_spread_skips_proto_setter_and_marks_spread_getters_uncertain() {
    let facts = facts_with_call_eligibility(
        "function protoUncertain() { ({ set ['__proto__'](_next: unknown) {}, ...{ __proto__: null } })['__proto__'] = 1; }\n\
         function computedProtoOverwrites() { ({ set ['__proto__'](_next: unknown) {}, ...{ ['__proto__']: null } })['__proto__'] = 1; }\n\
         function shorthandProtoOverwrites() { const __proto__ = null; ({ set ['__proto__'](_next: unknown) {}, ...{ __proto__ } })['__proto__'] = 1; }\n\
         function spreadGetter() { ({ get value() { return 0 }, ...{ get value() { return 1 } } })['value']; }\n\
         function spreadUnusedObjectGetter() { const _obj = { ...{ get value() { return 1 } } }; }\n\
         function spreadGetterBeforeLaterKey() { ({ ...{ get other() { return 1 } }, value: 0 })['value']; }\n\
         function spreadGetterStaticRead() { ({ ...{ get other() { return 1 } } }).value; }\n\
         function spreadShadowedGetterOverwrites() { ({ get value() { return 0 }, ...{ get value() { return 1 }, value: 0 } })['value']; }\n\
         function spreadPairedAccessor() { ({ set value(_next: number) {}, ...{ get value() { return 1 }, set value(_next: number) {} } })['value'] = 1; }\n\
         function spreadSetterOnlyOverwrites() { ({ set value(_next: number) {}, ...{ set value(_next: number) {} } })['value'] = 1; }\n\
         function nestedSpreadGetter() { ({ get value() { return 0 }, ...{ ...{ get other() { return 1 } }, value: 0 } })['value']; }\n\
         function dynamicKeySpreadOverwrites(key: string) { ({ set value(_next: number) {}, ...{ value: 0 } })[key] = 1; }\n\
         function spreadDataOverwrites() { ({ get value() { return 0 }, ...{ value: 0 } })['value']; }",
    );
    let callers: std::collections::BTreeSet<_> = facts
        .value_flow
        .inline_accessor_calls
        .iter()
        .filter_map(|call| call.caller.as_deref())
        .collect();
    assert_eq!(
        callers,
        std::collections::BTreeSet::from([
            "nestedSpreadGetter",
            "protoUncertain",
            "spreadGetter",
            "spreadGetterBeforeLaterKey",
            "spreadGetterStaticRead",
            "spreadPairedAccessor",
            "spreadUnusedObjectGetter",
        ])
    );
}

#[test]
fn fixture_computed_object_keys_use_enclosing_scope_before_callable_values() {
    let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/codebase-analysis/import-facts/fixture/computed-key-enclosing-scope.mts",
    );
    let source = std::fs::read_to_string(&fixture).expect("fixture file should exist");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    let facts = extract_import_facts_with_demands_and_forwarders(
        &parsed.program,
        &source,
        ExtractDemands {
            value_flow: true,
            identifier_provenance: true,
            call_eligibility: true,
            ..ExtractDemands::default()
        },
        Default::default(),
    );

    let accessor_callers: std::collections::BTreeSet<_> = facts
        .value_flow
        .inline_accessor_calls
        .iter()
        .filter_map(|call| call.caller.as_deref())
        .collect();
    assert_eq!(
        accessor_callers,
        std::collections::BTreeSet::from([
            "computedArrowKeyEnclosing",
            "computedFunctionKeyEnclosing",
            "computedMethodKeyEnclosing",
        ])
    );
    assert!(facts.function_calls.iter().any(|call| {
        call.callee == "verify" && call.caller.as_deref() == Some("directComputedCallEnclosing")
    }));

    for scope in [
        "staticBodiesStayNested/registry/method",
        "staticBodiesStayNested/registry/function",
        "staticBodiesStayNested/registry/arrow",
    ] {
        assert!(
            facts
                .function_calls
                .iter()
                .any(|call| { call.callee == "unproven" && call.caller.as_deref() == Some(scope) }),
            "method and property bodies must remain in their callable scope: {scope}"
        );
    }
}
