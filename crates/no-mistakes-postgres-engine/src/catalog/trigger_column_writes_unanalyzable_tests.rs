use super::trigger_column_writes_tests::catalog_with_triggers;
use super::{SchemaCatalog, TriggerColumnWrite};

fn write(catalog: &SchemaCatalog) -> TriggerColumnWrite<'_> {
    catalog.before_update_column_write(catalog.table("orders").unwrap(), "updated_at")
}

const TRIGGER: &str = r#"{ "t": { "definition": "CREATE TRIGGER t BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.f()" } }"#;

#[test]
fn missing_function_is_unanalyzable() {
    let missing = catalog_with_triggers(TRIGGER, "{}");
    assert_eq!(write(&missing), TriggerColumnWrite::Unanalyzable("t"));
}

#[test]
fn untokenizable_body_is_unanalyzable() {
    let untokenizable = catalog_with_triggers(
        TRIGGER,
        r#"{ "public.f()": { "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := 'oops; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(write(&untokenizable), TriggerColumnWrite::Unanalyzable("t"));
}

#[test]
fn proven_non_writer_is_none() {
    let proven = catalog_with_triggers(
        TRIGGER,
        r#"{ "public.f()": { "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(write(&proven), TriggerColumnWrite::None);
}

#[test]
fn proven_writer_wins_over_unanalyzable_trigger() {
    let both = catalog_with_triggers(
        r#"{ "a_unknown": { "definition": "CREATE TRIGGER a_unknown BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.gone()" }, "b_touch": { "definition": "CREATE TRIGGER b_touch BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.f()" } }"#,
        r#"{ "public.f()": { "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(write(&both), TriggerColumnWrite::Maintained("b_touch"));
}
