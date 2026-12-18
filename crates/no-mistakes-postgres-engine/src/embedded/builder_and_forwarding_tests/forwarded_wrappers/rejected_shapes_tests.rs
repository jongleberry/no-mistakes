use super::source_calls;
use crate::{EmbeddedSqlOptions, TrustedSqlTag};

#[test]
fn rejected_forwarding_shapes_keep_dynamic_executor_applications() {
    let facts = source_calls(
        r#"import { read } from "db";
function forward(tx, statement) { return tx(statement); }
forward(read, "SELECT 1", "extra");
forward(read, "SELECT 2", ...[]);
forward?.(read, "SELECT 3");
function reverse(statement, tx) { return tx(statement); }
reverse("SELECT 4", read, "extra");
forward(read, "SELECT 5");
reverse(...["SELECT 6", noop], read);
reverse(...["SELECT 7"], read);
reverse(...["SELECT 8", read]);
reverse(...["SELECT 9", ...[read]]);
reverse(...values, read);
reverse("SELECT 10");
"#,
        &EmbeddedSqlOptions::configured("db", &[]),
    );
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| {
            (
                call.callee.as_str(),
                call.sql_text.as_deref(),
                call.line,
                call.is_unanalyzable(),
            )
        })
        .collect();
    assert_eq!(
        found,
        [
            ("read", None, 3, true),
            ("read", None, 4, true),
            ("read", None, 5, true),
            ("read", None, 7, true),
            ("read", Some("SELECT 5"), 8, false),
            ("read", None, 10, true),
            ("read", None, 11, true),
            ("read", None, 12, true),
        ]
    );
    assert!(
        facts.calls[..4].iter().all(|call| {
            call.sql_source_positions.is_empty()
                && call.sql_source_offsets.is_empty()
                && call.recovered_placeholder_positions.is_empty()
                && call.declaration_line.is_none()
                && call.bound_value_origins.is_empty()
                && call.bound_value_sql.is_none()
                && call.bound_parameters.is_empty()
                && call.stable_prelock_parameters.is_empty()
        }),
        "{facts:#?}"
    );
}

fn spread_source(spread: &str) -> String {
    format!(
        "import {{ read }} from \"db\";\n\
         function reverse(statement, tx) {{ return tx(statement); }}\n\
         reverse(...[{spread}], read);\n"
    )
}

#[test]
fn unbounded_spread_widths_do_not_resolve_executor_positions() {
    let deep = (0..16).fold("read".to_string(), |inner, _| format!("...[{inner}]"));
    let wide = (0..=32)
        .map(|element| element.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let overflowing = format!(
        "...[{}],0",
        (0..32)
            .map(|element| element.to_string())
            .collect::<Vec<_>>()
            .join(",")
    );
    for spread in [deep, wide, overflowing] {
        let facts = source_calls(
            &spread_source(&spread),
            &EmbeddedSqlOptions::configured("db", &[]),
        );
        assert_eq!(facts.executor_bindings, ["read"], "{spread}: {facts:#?}");
        assert!(facts.calls.is_empty(), "{spread}: {facts:#?}");
    }
}

#[test]
fn executor_argument_mutations_apply_before_the_sql_slot_is_read() {
    // Arguments evaluate left to right: the append inside the conditional
    // executor runs before the SQL slot reads `q`, so the proven SQL must
    // include the mutation rather than the pre-append snapshot.
    let facts = source_calls(
        r#"import { query, sql } from "db";
function forward(tx, q, values) { return tx(q, values); }
const q = sql`SELECT 1`;
forward(q.append(sql` OFFSET 1`) ? query : query, q, []);
"#,
        &EmbeddedSqlOptions::configured("db", &[]).with_trusted_sql_tags(&[TrustedSqlTag {
            module: "db".into(),
            name: "sql".into(),
        }]),
    );
    let found: Vec<_> = facts
        .calls
        .iter()
        .map(|call| call.sql_text.as_deref())
        .collect();
    assert_eq!(found, [Some("SELECT 1 OFFSET 1")]);
}
