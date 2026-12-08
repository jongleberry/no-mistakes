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

fn with_body(body: &str) -> SchemaCatalog {
    catalog_with_triggers(
        TRIGGER,
        &format!(
            r#"{{ "public.f()": {{ "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ {body} $$" }} }}"#
        ),
    )
}

#[test]
fn unrecognised_new_writes_are_unanalyzable() {
    for body in [
        "BEGIN NEW := jsonb_populate_record(NEW, '{}'::jsonb); RETURN NEW; END;",
        "BEGIN SELECT * INTO NEW FROM orders LIMIT 1; RETURN NEW; END;",
        "BEGIN NEW.updated_at[1] := now(); RETURN NEW; END;",
        "BEGIN NEW.updated_at.field := now(); RETURN NEW; END;",
        "BEGIN SELECT a, now() INTO a, NEW.updated_at; RETURN NEW; END;",
    ] {
        assert_eq!(
            write(&with_body(body)),
            TriggerColumnWrite::Unanalyzable("t"),
            "{body}"
        );
    }
}

#[test]
fn into_new_column_is_a_proven_write() {
    for body in [
        "BEGIN SELECT now() INTO NEW.updated_at; RETURN NEW; END;",
        "BEGIN EXECUTE 'SELECT now()' INTO STRICT NEW.updated_at; RETURN NEW; END;",
    ] {
        assert_eq!(
            write(&with_body(body)),
            TriggerColumnWrite::Maintained("t"),
            "{body}"
        );
    }
}

#[test]
fn reads_of_new_stay_proven_non_writers() {
    for body in [
        "BEGIN PERFORM to_jsonb(NEW); PERFORM coalesce(1, NEW.updated_at); RETURN NEW; END;",
        "BEGIN SELECT now() INTO NEW.other; RETURN NEW; END;",
        "BEGIN INSERT INTO new.updated_at (id) VALUES (1); RETURN NEW; END;",
        "BEGIN PERFORM 1 FROM orders o WHERE o.id = 1 ORDER BY o.id, NEW.updated_at; RETURN NEW; END;",
    ] {
        assert_eq!(write(&with_body(body)), TriggerColumnWrite::None, "{body}");
    }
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
