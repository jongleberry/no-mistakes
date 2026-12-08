use super::trigger_column_writes::plpgsql_writes_new_column;

fn plpgsql_assigns_new_column(body: &str, column: &str) -> bool {
    plpgsql_writes_new_column(body, column) == Some(true)
}
use super::SchemaCatalog;

fn catalog_with_triggers(triggers_json: &str, functions_json: &str) -> SchemaCatalog {
    let json = format!(
        r#"{{
  "coverage": "complete",
  "formatVersion": 2,
  "schema": "public",
  "tables": {{
    "orders": {{
      "relationKind": "table",
      "columns": {{
        "id": {{ "dataType": "uuid", "nullable": false, "ordinalPosition": 1 }},
        "updated_at": {{ "dataType": "timestamp with time zone", "nullable": false, "ordinalPosition": 2 }},
        "UpdatedAt": {{ "dataType": "timestamp with time zone", "nullable": false, "ordinalPosition": 3 }}
      }},
      "triggers": {triggers_json}
    }}
  }},
  "functions": {functions_json}
}}"#
    );
    SchemaCatalog::from_json(&json).expect("valid test catalog")
}

#[test]
fn detects_plpgsql_colon_eq_and_eq_assignments_to_new_column() {
    assert!(plpgsql_assigns_new_column(
        "BEGIN NEW.updated_at := now(); RETURN NEW; END;",
        "updated_at"
    ));
    assert!(!plpgsql_assigns_new_column(
        "BEGIN IF NEW.updated_at = OLD.updated_at THEN RETURN NEW; END IF; END;",
        "updated_at"
    ));

    let colon_eq = catalog_with_triggers(
        r#"{ "touch_colon": { "definition": "CREATE TRIGGER touch_colon BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.touch_fn()" } }"#,
        r#"{ "public.touch_fn()": { "definition": "CREATE FUNCTION public.touch_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$" } }"#,
    );
    let table = colon_eq.table("orders").unwrap();
    assert_eq!(
        colon_eq.before_update_column_trigger(table, "updated_at"),
        Some("touch_colon")
    );

    let eq_assign = catalog_with_triggers(
        r#"{ "touch_eq": { "definition": "CREATE TRIGGER touch_eq BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.touch_fn()" } }"#,
        r#"{ "public.touch_fn()": { "definition": "CREATE FUNCTION public.touch_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF true THEN NEW.updated_at = now(); END IF; RETURN NEW; END; $$" } }"#,
    );
    let table = eq_assign.table("orders").unwrap();
    assert_eq!(
        eq_assign.before_update_column_trigger(table, "updated_at"),
        Some("touch_eq")
    );
}

#[test]
fn ignores_plpgsql_if_comparisons_and_non_before_row_update_triggers() {
    let readonly = catalog_with_triggers(
        r#"{ "guard_cmp": { "definition": "CREATE TRIGGER guard_cmp BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.guard_fn()" } }"#,
        r#"{ "public.guard_fn()": { "definition": "CREATE FUNCTION public.guard_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF NEW.updated_at = OLD.updated_at THEN RETURN NEW; END IF; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(
        readonly.before_update_column_trigger(readonly.table("orders").unwrap(), "updated_at"),
        None
    );

    for (name, timing_clause) in [
        ("after_upd", "AFTER UPDATE ON public.orders FOR EACH ROW"),
        ("before_ins", "BEFORE INSERT ON public.orders FOR EACH ROW"),
        (
            "stmt_upd",
            "BEFORE UPDATE ON public.orders FOR EACH STATEMENT",
        ),
    ] {
        let catalog = catalog_with_triggers(
            &format!(
                r#"{{ "{name}": {{ "definition": "CREATE TRIGGER {name} {timing_clause} EXECUTE FUNCTION public.touch_fn()" }} }}"#
            ),
            r#"{ "public.touch_fn()": { "definition": "CREATE FUNCTION public.touch_fn() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$" } }"#,
        );
        assert_eq!(
            catalog.before_update_column_trigger(catalog.table("orders").unwrap(), "updated_at"),
            None,
            "{name} must not match"
        );
    }
}

#[test]
fn detects_moddatetime_quoted_unquoted_and_tg_argv_triggers() {
    let moddatetime_quoted = catalog_with_triggers(
        r#"{ "events_moddatetime": { "definition": "CREATE TRIGGER events_moddatetime BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION moddatetime('updated_at')" } }"#,
        "{}",
    );
    assert_eq!(
        moddatetime_quoted.before_update_column_trigger(
            moddatetime_quoted.table("orders").unwrap(),
            "updated_at"
        ),
        Some("events_moddatetime")
    );

    let moddatetime_unquoted = catalog_with_triggers(
        r#"{ "events_moddatetime_unquoted": { "definition": "CREATE TRIGGER events_moddatetime_unquoted BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION moddatetime(updated_at)" } }"#,
        "{}",
    );
    assert_eq!(
        moddatetime_unquoted.before_update_column_trigger(
            moddatetime_unquoted.table("orders").unwrap(),
            "updated_at"
        ),
        Some("events_moddatetime_unquoted")
    );

    let quoted_col = catalog_with_triggers(
        r#"{ "touch_camel": { "definition": "CREATE TRIGGER touch_camel BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.touch_camel()" } }"#,
        r#"{ "public.touch_camel()": { "definition": "CREATE FUNCTION public.touch_camel() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.\"UpdatedAt\" := now(); RETURN NEW; END; $$" } }"#,
    );
    let table = quoted_col.table("orders").unwrap();
    assert_eq!(
        quoted_col.before_update_column_trigger(table, "UpdatedAt"),
        Some("touch_camel")
    );
    assert_eq!(
        quoted_col.before_update_column_trigger(table, "updatedat"),
        None
    );

    let readonly_tg_argv = catalog_with_triggers(
        r#"{ "dyn_audit": { "definition": "CREATE TRIGGER dyn_audit BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.audit_tg_argv('updated_at')" } }"#,
        r#"{ "public.audit_tg_argv()": { "definition": "CREATE FUNCTION public.audit_tg_argv() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM TG_ARGV[0]; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(
        readonly_tg_argv
            .before_update_column_trigger(readonly_tg_argv.table("orders").unwrap(), "updated_at"),
        None
    );

    let unknown_fn = catalog_with_triggers(
        r#"{ "audit_fn": { "definition": "CREATE TRIGGER audit_fn BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.audit_column('updated_at')" } }"#,
        "{}",
    );
    assert_eq!(
        unknown_fn.before_update_column_trigger(unknown_fn.table("orders").unwrap(), "updated_at"),
        None
    );

    let moddatetime_mixed_case = catalog_with_triggers(
        r#"{ "events_moddatetime_camel": { "definition": "CREATE TRIGGER events_moddatetime_camel BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION moddatetime('UpdatedAt')" } }"#,
        "{}",
    );
    let table = moddatetime_mixed_case.table("orders").unwrap();
    assert_eq!(
        moddatetime_mixed_case.before_update_column_trigger(table, "UpdatedAt"),
        Some("events_moddatetime_camel")
    );
    assert_eq!(
        moddatetime_mixed_case.before_update_column_trigger(table, "updatedat"),
        None
    );

    let case_expr_readonly = catalog_with_triggers(
        r#"{ "ro_case": { "definition": "CREATE TRIGGER ro_case BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.ro_case()" } }"#,
        r#"{ "public.ro_case()": { "definition": "CREATE FUNCTION public.ro_case() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN PERFORM CASE WHEN true THEN NEW.updated_at = OLD.updated_at ELSE false END; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(
        case_expr_readonly.before_update_column_trigger(
            case_expr_readonly.table("orders").unwrap(),
            "updated_at"
        ),
        None
    );

    let nested_case_and_if_assign = catalog_with_triggers(
        r#"{ "nested_if": { "definition": "CREATE TRIGGER nested_if BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.nested_if()" } }"#,
        r#"{ "public.nested_if()": { "definition": "CREATE FUNCTION public.nested_if() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN IF true THEN PERFORM CASE WHEN true THEN NEW.updated_at = OLD.updated_at END; NEW.updated_at = now(); END IF; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(
        nested_case_and_if_assign.before_update_column_trigger(
            nested_case_and_if_assign.table("orders").unwrap(),
            "updated_at"
        ),
        Some("nested_if")
    );

    let case_stmt_assign = catalog_with_triggers(
        r#"{ "case_stmt": { "definition": "CREATE TRIGGER case_stmt BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.case_stmt()" } }"#,
        r#"{ "public.case_stmt()": { "definition": "CREATE FUNCTION public.case_stmt() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN CASE WHEN true THEN NEW.updated_at = now(); END CASE; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(
        case_stmt_assign
            .before_update_column_trigger(case_stmt_assign.table("orders").unwrap(), "updated_at"),
        Some("case_stmt")
    );

    let for_case_loop = catalog_with_triggers(
        r#"{ "for_case_loop": { "definition": "CREATE TRIGGER for_case_loop BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.for_case_loop()" } }"#,
        r#"{ "public.for_case_loop()": { "definition": "CREATE FUNCTION public.for_case_loop() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN FOR stamp IN SELECT CASE WHEN NEW.active THEN now() ELSE OLD.updated_at END LOOP NEW.updated_at := stamp; END LOOP; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(
        for_case_loop
            .before_update_column_trigger(for_case_loop.table("orders").unwrap(), "updated_at"),
        Some("for_case_loop")
    );
}

#[test]
fn separates_unanalyzable_triggers_from_proven_non_writers() {
    use super::TriggerColumnWrite;
    let trigger = r#"{ "t": { "definition": "CREATE TRIGGER t BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.f()" } }"#;
    fn write(catalog: &SchemaCatalog) -> TriggerColumnWrite<'_> {
        catalog.before_update_column_write(catalog.table("orders").unwrap(), "updated_at")
    }

    let missing = catalog_with_triggers(trigger, "{}");
    assert_eq!(write(&missing), TriggerColumnWrite::Unanalyzable("t"));

    let untokenizable = catalog_with_triggers(
        trigger,
        r#"{ "public.f()": { "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := 'oops; RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(write(&untokenizable), TriggerColumnWrite::Unanalyzable("t"));

    let proven = catalog_with_triggers(
        trigger,
        r#"{ "public.f()": { "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(write(&proven), TriggerColumnWrite::None);

    let both = catalog_with_triggers(
        r#"{ "a_unknown": { "definition": "CREATE TRIGGER a_unknown BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.gone()" }, "b_touch": { "definition": "CREATE TRIGGER b_touch BEFORE UPDATE ON public.orders FOR EACH ROW EXECUTE FUNCTION public.f()" } }"#,
        r#"{ "public.f()": { "definition": "CREATE FUNCTION public.f() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN NEW.updated_at := now(); RETURN NEW; END; $$" } }"#,
    );
    assert_eq!(write(&both), TriggerColumnWrite::Maintained("b_touch"));
}
