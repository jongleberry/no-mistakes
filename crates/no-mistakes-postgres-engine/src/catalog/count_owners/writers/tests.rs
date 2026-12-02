use super::effects;
use crate::catalog::CatalogFunction;

fn function(language: Option<&str>, body: Option<&str>) -> CatalogFunction {
    CatalogFunction {
        key: "public.f".into(),
        name: "f".into(),
        signature: None,
        language: language.map(Into::into),
        returns_set: None,
        returns_trigger: true,
        returns_event_trigger: false,
        definition: String::new(),
        body: body.map(Into::into),
        body_is_expression: false,
        body_span: None,
        null_input: String::new(),
        security: String::new(),
        parallel: String::new(),
        leakproof: String::new(),
        volatility: String::new(),
        return_contract: String::new(),
        planner: String::new(),
    }
}

fn reason(language: Option<&str>, body: Option<&str>) -> &'static str {
    let result = effects(&function(language, body));
    assert!(result.is_err(), "{language:?} {body:?}");
    result.err().unwrap()
}

#[test]
fn effects_report_why_a_trigger_function_cannot_be_analyzed() {
    assert_eq!(
        reason(Some("plpgsql"), None),
        "trigger function body is missing"
    );
    assert_eq!(
        reason(Some("plpgsql"), Some("RETURN NEW")),
        "trigger body is not a supported PL/pgSQL block"
    );
    assert_eq!(
        reason(Some("sql"), Some("UPDATE ((")),
        "trigger function SQL could not be parsed"
    );
    assert_eq!(
        reason(Some("c"), Some("x")),
        "trigger function language has no write analysis"
    );
    assert_eq!(
        reason(None, Some("x")),
        "trigger function language has no write analysis"
    );
    assert_eq!(
        reason(Some("sql"), Some("CREATE TABLE t (a int)")),
        "trigger statement effects are unknown"
    );
    assert_eq!(
        reason(Some("sql"), Some("SELECT now()")),
        "trigger function calls may have indirect effects"
    );
    for body in [
        "SELECT * FROM public.change_counter()",
        "UPDATE public.audit_log SET task_id = src.id FROM public.change_counter() AS src",
        "SELECT * FROM LATERAL public.change_counter()",
        "SELECT * FROM TABLE(public.change_counter())",
    ] {
        assert_eq!(
            reason(Some("sql"), Some(body)),
            "trigger table function calls may have indirect effects",
            "{body}"
        );
    }
}

#[test]
fn effects_collect_writes_and_the_counter_increment() {
    let body = "BEGIN UPDATE public.p SET n = n + 1 WHERE id = NEW.pid; RETURN NEW; END";
    let found = effects(&function(Some("plpgsql"), Some(body))).unwrap();
    assert!(found.increment.is_some());
    assert_eq!(found.writes.len(), 1);
    assert!(!found.writes[0].only);
    let sql = effects(&function(Some("sql"), Some("DELETE FROM public.p"))).unwrap();
    assert!(sql.increment.is_none());
    assert_eq!(sql.writes.len(), 1);
    assert!(!sql.writes[0].only);
    let only_update = effects(&function(
        Some("sql"),
        Some("UPDATE ONLY public.p SET n = 0"),
    ))
    .unwrap();
    assert!(only_update.writes[0].only);
    let only_delete = effects(&function(
        Some("sql"),
        Some("DELETE FROM ONLY public.p WHERE id = 1"),
    ))
    .unwrap();
    assert!(only_delete.writes[0].only);
    let upsert = effects(&function(
        Some("sql"),
        Some("INSERT INTO public.p (id, n) VALUES (1, 0) ON CONFLICT (id) DO UPDATE SET n = 1"),
    ))
    .unwrap();
    assert_eq!(upsert.writes.len(), 2);
    let merge = effects(&function(
        Some("sql"),
        Some(
            "MERGE INTO ONLY public.p USING public.s ON p.id = s.id \
             WHEN MATCHED AND s.id = 1 THEN UPDATE SET n = 0 \
             WHEN MATCHED AND s.id = 2 THEN DELETE \
             WHEN MATCHED THEN DO NOTHING \
             WHEN NOT MATCHED THEN INSERT (id) VALUES (s.id)",
        ),
    ))
    .unwrap();
    assert_eq!(merge.writes.len(), 3);
    assert!(merge.writes[0].only);
    assert!(merge.writes[1].only);
    assert!(!merge.writes[2].only);
    let pure_factors = effects(&function(
        Some("sql"),
        Some(
            "SELECT * FROM (SELECT id FROM public.p) sub \
             JOIN (public.p AS a JOIN public.p AS b ON a.id = b.id) ON sub.id = a.id \
             CROSS JOIN UNNEST(ARRAY[1, 2])",
        ),
    ))
    .unwrap();
    assert!(pure_factors.writes.is_empty());
}
