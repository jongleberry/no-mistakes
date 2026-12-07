use super::super::supplement_from_value;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn check_normalization_handles_casts_builtins_negations_and_unparseable_checks() {
    let sql = "
        CREATE TABLE items (
            name text,
            code varchar(16),
            status varchar(16),
            other text,
            CONSTRAINT rev_literal CHECK ('' <> name),
            CONSTRAINT negated CHECK (NOT (name <> '')),
            CONSTRAINT is_null_chk CHECK ((name <> '') IS NULL),
            CONSTRAINT is_not_null_chk CHECK ((name <> '') IS NOT NULL),
            CONSTRAINT trimmed CHECK (btrim(code) <> ''),
            CONSTRAINT coalesced CHECK (coalesce(code, '') <> ''),
            CONSTRAINT len_chk CHECK (length(code) > 0),
            CONSTRAINT qual_lower CHECK (pg_catalog.lower(code) <> ''),
            CONSTRAINT concat_chk CHECK (name || 'x' <> ''),
            CONSTRAINT text_not_in CHECK (name NOT IN ('a', 'b')),
            CONSTRAINT varchar_not_in CHECK (status NOT IN ('open', 'closed')),
            CONSTRAINT varchar_in CHECK (code IN ('a', 'b')),
            CONSTRAINT text_in CHECK (name IN ('a', 'b')),
            CONSTRAINT custom_unary CHECK (validate_bool((NOT (name <> '')))),
            CONSTRAINT custom_notnull CHECK (validate_bool((name <> '') IS NOT NULL)),
            CONSTRAINT custom_nested CHECK (outer_fn(validate_code((code)))),
            CONSTRAINT custom_cast CHECK (app.lower(code)),
            CONSTRAINT app_lower_drift CHECK (app.lower(code)),
            CONSTRAINT any_non_array CHECK (name = ''),
            CONSTRAINT missing_arr_cast CHECK (code IN ('a')),
            CONSTRAINT wrong_arr_cast CHECK (code IN ('a')),
            CONSTRAINT unparseable CHECK (name <> '')
        );
    ";
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let result = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete",
            "formatVersion": 2,
            "schema": "public",
            "tables": {
                "items": {
                    "columns": {
                        "name": {"dataType": "text", "nullable": true, "ordinalPosition": 1},
                        "code": {"dataType": "character varying(16)", "nullable": true, "ordinalPosition": 2},
                        "status": {"dataType": "character varying(16)", "nullable": true, "ordinalPosition": 3},
                        "other": {"dataType": "text", "nullable": true, "ordinalPosition": 4}
                    },
                    "checkConstraints": {
                        "rev_literal": {"definition": "CHECK ((''::text <> name))", "validated": true},
                        "negated": {"definition": "CHECK ((NOT (name <> ''::text)))", "validated": true},
                        "is_null_chk": {"definition": "CHECK (((name <> ''::text) IS NULL))", "validated": true},
                        "is_not_null_chk": {"definition": "CHECK (((name <> ''::text) IS NOT NULL))", "validated": true},
                        "trimmed": {"definition": "CHECK ((btrim((code)::text) <> ''::text))", "validated": true},
                        "coalesced": {"definition": "CHECK ((COALESCE((code)::text, ''::text) <> ''::text))", "validated": true},
                        "len_chk": {"definition": "CHECK ((length((code)::text) > 0))", "validated": true},
                        "qual_lower": {"definition": "CHECK ((pg_catalog.lower((code)::text) <> ''::text))", "validated": true},
                        "concat_chk": {"definition": "CHECK (((name || 'x'::text) <> ''::text))", "validated": true},
                        "text_not_in": {"definition": "CHECK ((name <> ALL (ARRAY['a'::text, 'b'::text])))", "validated": true},
                        "varchar_not_in": {"definition": "CHECK (((status)::text <> ALL ((ARRAY['open'::character varying, 'closed'::character varying])::text[])))", "validated": true},
                        "varchar_in": {"definition": "CHECK (((code)::text IN ('a'::character varying, 'b'::character varying)))", "validated": true},
                        "text_in": {"definition": "CHECK ((name IN ('a'::text, 'b'::text)))", "validated": true},
                        "custom_unary": {"definition": "CHECK (validate_bool(NOT (name <> '')))", "validated": true},
                        "custom_notnull": {"definition": "CHECK (validate_bool((name <> '') IS NOT NULL))", "validated": true},
                        "custom_nested": {"definition": "CHECK (outer_fn(validate_code(code)))", "validated": true},
                        "custom_cast": {"definition": "CHECK (app.lower((code)::varchar))", "validated": true},
                        "app_lower_drift": {"definition": "CHECK (app.lower((code)::text))", "validated": true},
                        "any_non_array": {"definition": "CHECK ((name = ANY (other)))", "validated": true},
                        "missing_arr_cast": {"definition": "CHECK (((code)::text = ANY (ARRAY['a'::character varying])))", "validated": true},
                        "wrong_arr_cast": {"definition": "CHECK (((code)::text = ANY ((ARRAY['a'::character varying])::integer[])))", "validated": true},
                        "unparseable": {"definition": "CHECK (((", "validated": true}
                    }
                }
            }
        }),
    )
    .unwrap();
    let objects: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        objects,
        [
            "constraint:public.items.any_non_array",
            "constraint:public.items.app_lower_drift",
            "constraint:public.items.custom_cast",
            "constraint:public.items.missing_arr_cast",
            "constraint:public.items.unparseable",
            "constraint:public.items.wrong_arr_cast",
        ]
    );
}

#[test]
fn varchar_char_and_numeric_defaults_strip_unmodified_base_casts() {
    let sql = r#"
        CREATE TABLE defaults (
            status varchar(20) NOT NULL DEFAULT 'pending',
            short_var varchar(20) NOT NULL DEFAULT 'pending',
            country char(2) NOT NULL DEFAULT 'us',
            amount numeric(10, 2) NOT NULL DEFAULT '1.23',
            tags varchar(20)[] NOT NULL DEFAULT '{}',
            char_trunc char(2) NOT NULL DEFAULT 'us'::char,
            trunc_drift varchar(20) NOT NULL DEFAULT 'pending',
            type_drift varchar(20) NOT NULL DEFAULT 'pending',
            val_drift varchar(20) NOT NULL DEFAULT 'pending',
            custom "CustomType" NOT NULL DEFAULT 'a'
        );
    "#;
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("01.sql", &facts)]);
    let col = |ty: &str, def: &str, pos: i32| serde_json::json!({"dataType": ty, "nullable": false, "ordinalPosition": pos, "defaultExpression": def});
    let res = supplement_from_value(
        &state,
        Some("public"),
        serde_json::json!({
            "coverage": "complete", "formatVersion": 2, "schema": "public",
            "tables": { "defaults": { "columns": {
                "status": col("character varying(20)", "'pending'::character varying", 1),
                "short_var": col("character varying(20)", "'pending'::varchar", 2),
                "country": col("character(2)", "'us'::bpchar", 3),
                "amount": col("numeric(10,2)", "'1.23'::numeric", 4),
                "tags": col("character varying(20)[]", "'{}'::text[]", 5),
                "char_trunc": col("character(2)", "'us'::bpchar", 6),
                "trunc_drift": col("character varying(20)", "'pending'::character varying(10)", 7),
                "type_drift": col("character varying(20)", "'pending'::text", 8),
                "val_drift": col("character varying(20)", "'active'::character varying", 9),
                "custom": col("\"CustomType\"", "'a'::\"CustomType\"", 10)
            } } }
        }),
    )
    .unwrap();
    let objects: Vec<_> = res.conflicts.iter().map(|c| c.object.as_str()).collect();
    assert_eq!(
        objects,
        [
            "column:public.defaults.tags",
            "column:public.defaults.char_trunc",
            "column:public.defaults.trunc_drift",
            "column:public.defaults.type_drift",
            "column:public.defaults.val_drift",
            "column:public.defaults.custom"
        ]
    );
}
