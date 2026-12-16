use super::super::comments::{strip_comments, strip_sql_comments};
use super::super::extract::extract_ts_string_union;
use super::super::extract::{extract_ts_const_object_keys, extract_ts_const_object_property};
use super::matching_brace;
use super::{quoted_string_literal, top_level_entries, top_level_property_values};
use std::collections::BTreeSet;

#[test]
fn object_property_extraction_handles_nested_quoted_braces() {
    let source = r#"
const ROUTE_META = {
  users: { label: "brace \" }", slug: "users" },
  billing: { slug: 'billing' },
};
"#;

    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn object_property_extraction_handles_escaped_quote_literals() {
    let source = r#"
const ROUTE_META = {
  double: { slug: "a\"b" },
  single: { slug: 'can\'t' },
};
"#;

    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["a\"b".to_string(), "can't".to_string()])
    );
}

#[test]
fn object_key_extraction_handles_escaped_quote_literals() {
    let source = r#"
const ROUTE_META = {
  "a\"b": { slug: "quoted" },
  'can\'t': { slug: "single" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["a\"b".to_string(), "can't".to_string()])
    );
}

#[test]
fn object_extraction_ignores_matching_declarations_inside_literals() {
    let source = r#"
const docs = "const ROUTE_META = { legacy: { slug: 'legacy' } }";
const singleDocs = 'const ROUTE_META = { single: { slug: "single" } }';
const templateDocs = `const ROUTE_META = { template: { slug: "template" } }`;
const escapedDocs = "not closed yet \" const ROUTE_META = { escaped: { slug: 'escaped' } }";
const ROUTE_META = {
  users: { slug: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_key_extraction_ignores_unclosed_quoted_keys() {
    assert!(extract_ts_const_object_keys(
        r#"const ROUTE_META = { "unterminated: { slug: "ignored" } }"#,
        "ROUTE_META"
    )
    .is_empty());
}

#[test]
fn object_extraction_ignores_equals_in_type_annotations() {
    let source = r#"
const ROUTE_META: Record<string, () => { slug: string }> = {
  users: { slug: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_key_extraction_uses_only_top_level_keys() {
    let source = r#"
const ROUTE_META = {
  users: { slug: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_extraction_ignores_commented_matching_declarations() {
    let source = r#"
// const ROUTE_META = { legacy: { slug: "legacy" } };
const ROUTE_META = {
  users: { slug: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_extraction_skips_computed_keys() {
    let source = r#"
const ROUTE_META = {
  [ROUTES.users]: { slug: "users" },
  billing: { slug: "billing" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["billing".to_string()])
    );
}

#[test]
fn object_extraction_ignores_comment_braces_when_matching_body() {
    let source = r#"
const ROUTE_META = {
  // } old route map shape
  users: { slug: "users" },
  /* } block comment */
  billing: { slug: "billing" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn object_extraction_ignores_regex_literal_braces() {
    let source = r#"
const ROUTE_META = {
  users: { pattern: /}/, slug: "users" },
  billing: { pattern: /[{}]/, slug: "billing" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn object_extraction_handles_type_annotations_and_comments() {
    let source = r#"
export const ROUTE_META: Record<string, { slug: string }> = {
  // user route
  users: { slug: "users" },
  /* billing route */
  billing: { slug: "billing" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn object_extraction_handles_quoted_keys_unterminated_comments_and_final_values() {
    let source = r#"
const ROUTE_META = {
  "quoted-route": { slug: "quoted-route" },
  final: { slug: "final" }
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["final".to_string(), "quoted-route".to_string()])
    );
    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["final".to_string(), "quoted-route".to_string()])
    );
    assert!(
        extract_ts_const_object_keys("const ROUTE_META = { invalidEntry }", "ROUTE_META")
            .is_empty()
    );
    assert!(extract_ts_const_object_keys(
        "const ROUTE_META = { /* intentionally unterminated\n}",
        "ROUTE_META"
    )
    .is_empty());
}

#[test]
fn object_entry_parser_skips_ignorable_values_and_comments() {
    assert_eq!(
        top_level_entries(
            r#"
...buildRoutes("a", "b"),
__comment__
[dynamicKey("ignored")]: { slug: "ignored" },
// line comment
/* block comment */
users: { slug: "users" },
"#,
        ),
        vec![("users".to_string(), " { slug: \"users\" }".to_string())]
    );

    assert!(top_level_entries("...buildRoutes(\"a\", \"b\")").is_empty());
    assert!(top_level_entries("[dynamicKey(\"ignored\")]").is_empty());
    assert!(top_level_entries("/* unterminated").is_empty());
    assert!(top_level_entries("// no newline").is_empty());
}

#[test]
fn object_property_parser_rejects_unclosed_literals() {
    assert!(top_level_property_values("{ slug: \"unterminated }", "slug").is_empty());
    assert!(top_level_entries("\"unterminated").is_empty());
    assert!(quoted_string_literal("\"unterminated").is_none());
}

#[test]
fn comment_strippers_preserve_quoted_comment_markers_and_newlines() {
    assert_eq!(
        strip_comments(r#"const value = "not // a comment"; // removed"#),
        r#"const value = "not // a comment"; "#
    );
    assert_eq!(
        strip_comments("const value = `not /* a comment */`; /* removed */\nnext"),
        "const value = `not /* a comment */`; \nnext"
    );
    assert_eq!(
        strip_sql_comments("SELECT 'it''s -- quoted'; -- removed\nSELECT 1"),
        "SELECT 'it''s -- quoted'; \nSELECT 1"
    );
    assert_eq!(
        strip_sql_comments("SELECT 1 /* removed\nstill removed */\nSELECT 2"),
        "SELECT 1 \n\nSELECT 2"
    );
}

#[test]
fn ts_comment_stripping_preserves_declaration_token_boundaries() {
    assert_eq!(
        extract_ts_string_union(r#"type/* generated */RouteName = "users""#, "RouteName"),
        BTreeSet::from(["users".to_string()])
    );
    assert_eq!(
        extract_ts_const_object_keys(
            r#"const/* generated */ROUTE_META = { users: { slug: "users" } }"#,
            "ROUTE_META"
        ),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_helpers_cover_comment_quotes_and_ignored_entries() {
    let source = r#"
const ROUTE_META = {
  // ignored: { slug: "ignored" },
  literal: { slug: "literal" },
  block: /* { } */ { slug: "block" },
  array: [",", { ignored: true }],
  ...buildRoutes({ nested: "value" }),
  templated: { slug: `template-${"ignored"}` },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from([
            "array".to_string(),
            "block".to_string(),
            "literal".to_string(),
            "templated".to_string()
        ])
    );
    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["block".to_string(), "literal".to_string()])
    );
}

#[test]
fn object_helpers_cover_ignored_tail_entries_and_quoted_literals() {
    let source = r#"
const ROUTE_META = {
  'quoted-key': { slug: 'quoted' },
  ...buildRoutes({ nested: "value" }),
  // line comment before ignored tail
  /* block comment before ignored tail */
  [dynamicKey()]
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["quoted-key".to_string()])
    );
    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["quoted".to_string()])
    );
}

#[test]
fn object_helpers_stop_at_ignored_unclosed_tail_entries() {
    let source = r#"
const ROUTE_META = {
  literal: { slug: "literal" },
  ...buildRoutes({ nested: "value" })
};
const BROKEN = {
  literal: { slug: "literal" },
  /* unterminated
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["literal".to_string()])
    );
    assert!(extract_ts_const_object_keys(source, "BROKEN").is_empty());
}

#[test]
fn matching_brace_reports_unclosed_objects() {
    assert_eq!(matching_brace("const x = { a: 1", 10), None);
}

#[test]
fn matching_brace_handles_comments_strings_and_escapes() {
    assert_eq!(
        matching_brace(r#"const x = { value: "not } yet", done: true };"#, 10),
        Some(43)
    );
    assert_eq!(
        matching_brace(r#"const x = { value: 'escaped \' }', done: true };"#, 10),
        Some(46)
    );
    assert_eq!(
        matching_brace("const x = { value: `template }`, done: true };", 10),
        Some(44)
    );
    assert_eq!(
        matching_brace("const x = { // } comment\n done: true };", 10),
        Some(37)
    );
    assert_eq!(
        matching_brace("const x = { /* } comment */ done: true };", 10),
        Some(39)
    );
    assert_eq!(matching_brace("const x = { value: a / b };", 10), Some(25));
    assert_eq!(matching_brace("const x = { /* unterminated", 10), None);
}

#[test]
fn object_property_extraction_requires_whole_key_match() {
    let source = r#"
const ROUTE_META = {
  users: { grid: "compact", id: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "id"),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_property_extraction_ignores_nested_properties_and_spreads() {
    let source = r#"
const ROUTE_META = {
  ...COMMON_ROUTES,
  users: { seo: { slug: "seo-users" }, slug: "users" },
  billing: { slug: "billing" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
    assert_eq!(
        extract_ts_const_object_property(source, "ROUTE_META", "slug"),
        BTreeSet::from(["billing".to_string(), "users".to_string()])
    );
}

#[test]
fn object_property_extraction_ignores_terminal_spreads_and_non_literal_values() {
    assert!(
        extract_ts_const_object_keys("const ROUTE_META = { ...COMMON_ROUTES }", "ROUTE_META")
            .is_empty()
    );

    let source = r#"
const ROUTE_META = {
  users: "users",
  billing: { slug: ROUTE_BILLING },
};
"#;

    assert!(extract_ts_const_object_property(source, "ROUTE_META", "slug").is_empty());
}

#[test]
fn object_extraction_skips_spread_operands_with_nested_commas() {
    let source = r#"
const ROUTE_META = {
  ...buildRoutes("a", "b"),
  users: { slug: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["users".to_string()])
    );
}

#[test]
fn object_extraction_skips_computed_keys_with_nested_values() {
    let source = r#"
const ROUTE_META = {
  [buildKey("ignored", { nested: true })]: { slug: "ignored" },
  users: { slug: "users" },
};
"#;

    assert_eq!(
        extract_ts_const_object_keys(source, "ROUTE_META"),
        BTreeSet::from(["users".to_string()])
    );
}
