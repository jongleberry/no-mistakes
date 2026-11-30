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
}

#[test]
fn effects_collect_writes_and_the_counter_increment() {
    let body = "BEGIN UPDATE public.p SET n = n + 1 WHERE id = NEW.pid; RETURN NEW; END";
    let found = effects(&function(Some("plpgsql"), Some(body))).unwrap();
    assert!(found.increment.is_some());
    assert_eq!(found.writes.len(), 1);
    let sql = effects(&function(Some("sql"), Some("DELETE FROM public.p"))).unwrap();
    assert!(sql.increment.is_none());
    assert_eq!(sql.writes.len(), 1);
}
