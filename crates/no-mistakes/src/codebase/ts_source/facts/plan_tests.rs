use super::TsFactPlan;

#[test]
fn plan_empty_detection_tracks_all_flags() {
    assert!(TsFactPlan::default().is_empty());

    for plan in [
        TsFactPlan {
            per_item_calls: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            imports: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            symbols: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            source: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            call_sites: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            route_refs: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            backend_routes: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            queue_usage: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            queue_factory: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            http_calls: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            process_spawns: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            effect_calls: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            rsc_environment: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            trpc_router: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            trpc_calls: true,
            ..TsFactPlan::default()
        },
        TsFactPlan {
            builtin_receivers: true,
            ..TsFactPlan::default()
        },
    ] {
        assert!(!plan.is_empty());
    }
}

#[test]
fn plan_coverage_tracks_effect_and_rsc_facts() {
    let available = TsFactPlan {
        effect_calls: true,
        rsc_environment: true,
        ..TsFactPlan::default()
    };

    assert!(available.covers(TsFactPlan {
        effect_calls: true,
        ..TsFactPlan::default()
    }));
    assert!(available.covers(TsFactPlan {
        rsc_environment: true,
        ..TsFactPlan::default()
    }));
    assert!(!TsFactPlan::default().covers(TsFactPlan {
        effect_calls: true,
        ..TsFactPlan::default()
    }));
    assert!(!TsFactPlan::default().covers(TsFactPlan {
        rsc_environment: true,
        ..TsFactPlan::default()
    }));
    let receivers = TsFactPlan {
        builtin_receivers: true,
        ..TsFactPlan::default()
    };
    assert!(receivers.covers(receivers));
    assert!(!TsFactPlan::default().covers(receivers));
    let calls = TsFactPlan {
        function_calls: true,
        ..TsFactPlan::default()
    };
    let refs = TsFactPlan {
        symbol_references: true,
        ..TsFactPlan::default()
    };
    assert!(calls.covers(calls));
    assert!(!TsFactPlan::imports().covers(calls));
    assert!(!TsFactPlan::imports_and_symbols().covers(calls));
    assert!(refs.covers(refs));
    assert!(!calls.covers(refs));
    assert!(!TsFactPlan::default().covers(refs));
    assert!(!refs.is_empty());
    assert!(refs.needs_import_facts());
    assert!(TsFactPlan {
        resources: true,
        ..TsFactPlan::default()
    }
    .needs_import_facts());
}
