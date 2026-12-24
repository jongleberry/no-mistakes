use super::compile::compile;
use super::evaluate;
use super::Options;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

pub(super) const INDEX: &str = "\
schemaCatalogPath: schema.json\n\
patterns:\n  index: '^idx_{table}__[a-z0-9_]+$'\n\
abbreviations:\n  enabled: true\n";

pub(super) const PROPOSED: &str = r#"
schemaCatalogPath: db/schema.json
patterns:
  index: '^idx_{table}__[a-z0-9_]+$'
  uniqueIndex: '^(idx|uq)_{table}__[a-z0-9_]+$'
  trigger: '^trigger_[a-z0-9_]+$'
  function: '^fn_[a-z0-9_]+$'
  triggerFunction: '^fn_(reject|update|project|create|lock)_[a-z0-9_]+$'
  view: '^view_[a-z0-9_]+$'
  materializedView: '^mv_[a-z0-9_]+$'
  table: '^[a-z][a-z0-9_]*$'
  column: '^[a-z][a-z0-9_]*$'
  enum: '^[a-z][a-z0-9_]*$'
checkConstraintBackedIndexes: false
tableMinWords: 2
abbreviations:
  enabled: true
  minLetters: 3
plural:
  enabled: true
  objects: [table, enum]
  irregularPlurals: { person: people, child: children }
  uncountable: [data, metadata, feedback, media]
  nonPluralTokens: [status, analysis, sms, news, series]
  ignorePatterns: ['^link__']
deniedTokens:
  - token: cfg
    replacement: configuration
  - token: tmp
    replacement: temporary
spelling:
  acknowledgement: acknowledgment
doubleUnderscore:
  allowPattern: '^link__[a-z0-9]+(_[a-z0-9]+)*__[a-z0-9_]+__[a-z0-9_]+$'
allow:
  - object: 'table:legacy_cfg_values'
    reason: 'Name owned by an external replication tool'
"#;

pub(super) fn messages(yaml: &str, body: serde_json::Value) -> Vec<String> {
    findings(yaml, body)
        .into_iter()
        .map(|finding| finding.message)
        .collect()
}

pub(super) fn findings(yaml: &str, body: serde_json::Value) -> Vec<RuleFinding> {
    let options: Options = serde_yaml::from_str(yaml).unwrap();
    let compiled = compile(&options, None).unwrap();
    let mut root = body;
    if root.get("formatVersion").is_none() {
        root["formatVersion"] = serde_json::json!(2);
    }
    if root.get("coverage").is_none() {
        root["coverage"] = serde_json::json!("complete");
    }
    let catalog = SchemaCatalog::from_json(&root.to_string()).unwrap();
    evaluate(&catalog, &compiled, "schema.json").findings
}

pub(super) fn expect(yaml: &str, body: serde_json::Value, text: &str) {
    assert_eq!(messages(yaml, body), vec![text.to_string()]);
}

pub(super) fn expect_none(yaml: &str, body: serde_json::Value) {
    let messages = messages(yaml, body);
    assert!(messages.is_empty(), "{messages:#?}");
}

pub(super) fn index(table: &str, name: &str, unique: bool, backed: bool) -> serde_json::Value {
    serde_json::json!({
        "tables": {
            table: {
                "indexes": {
                    name: { "unique": unique, "constraintBacked": backed }
                }
            }
        }
    })
}

pub(super) fn table(name: &str) -> serde_json::Value {
    serde_json::json!({ "tables": { name: {} } })
}

pub(super) fn trigger_fn(name: &str, returns: &str) -> serde_json::Value {
    let definition = format!(
        "CREATE FUNCTION {name}() RETURNS {returns} LANGUAGE plpgsql AS $$ BEGIN RETURN NULL; END; $$"
    );
    serde_json::json!({ "functions": { name: { "definition": definition } } })
}

fn plural() -> String {
    "schemaCatalogPath: schema.json\nplural:\n  enabled: true\n  irregularPlurals: {person: people, child: children}\n  uncountable: [data, metadata, feedback, media]\n  nonPluralTokens: [status, analysis, sms, news, series]\n".to_string()
}

#[test]
fn valid_index_names() {
    let yaml = "\
schemaCatalogPath: schema.json\n\
patterns:\n  index: '^idx_{table}__[a-z0-9_]+$'\n  uniqueIndex: '^(idx|uq)_{table}__[a-z0-9_]+$'\n\
abbreviations:\n  enabled: true\n";
    expect_none(yaml, index("orders", "idx_orders__status", false, false));
    expect_none(
        yaml,
        serde_json::json!({"tables": {"orders": {"indexes": {
            "uq_orders__number": {"unique": true},
            "idx_orders__number": {"unique": true},
            "orders_pkey": {"unique": true, "primary": true, "constraintBacked": true}
        }}}}),
    );
    expect_none(yaml, index("orders", "idx_ordrs__status", false, false));
    expect_none(
        yaml,
        index(
            "order_line_items",
            "idx_ord_line_itms__order_id",
            false,
            false,
        ),
    );
    expect_none(
        yaml,
        index(
            "customer_invoice_lines",
            "idx_cust_inv_lines__invoice_id",
            false,
            false,
        ),
    );
    expect_none(
        yaml,
        index(
            "customer_subscription_renewal_reminder_delivery_attempts",
            "idx_cstmr_sbscrptn_rnwl_rmndr_dlvry_attmpts__account_id",
            false,
            false,
        ),
    );
    expect_none(
        yaml,
        index("order__archives", "idx_ord__arch__status", false, false),
    );
}

#[test]
fn valid_plural_names() {
    let yaml = plural();
    for name in [
        "account_people",
        "order_status_histories",
        "feedback",
        "data_events",
    ] {
        expect_none(&yaml, serde_json::json!({"tables": {name: {}}}));
    }
    expect_none(
        &format!("{yaml}  objects: [table, enum]\n"),
        serde_json::json!({"enums": {
            "invoice_statuses": {"values": ["open"]},
            "order_line_item_types": {"values": ["goods"]}
        }}),
    );
    expect_none(
        &yaml,
        serde_json::json!({"enums": {"invoice_status": {"values": ["open"]}}}),
    );
}

#[test]
fn external_referenced_enums_do_not_change_schema_local_naming() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/object-naming/external-enum-scope");
    let yaml = "schemaCatalogPath: schema.json\npatterns:\n  enum: '^[a-z][a-z0-9_]*$'\n";
    let run = |file: &str| {
        let source = std::fs::read_to_string(root.join(file)).unwrap();
        let catalog = serde_json::from_str(&source).unwrap();
        findings(yaml, catalog)
    };
    let baseline = run("baseline.json");
    let with_external = run("with-external-enum.json");
    assert_eq!(baseline, with_external);
    assert!(baseline
        .iter()
        .any(|finding| finding.target.as_deref() == Some("enum:BadLocalName")));
    assert!(baseline.iter().any(|finding| {
        finding
            .target
            .as_deref()
            .is_some_and(|target| target.contains("BadQualifiedName"))
    }));
    assert!(!with_external.iter().any(|finding| {
        finding.target.as_deref() == Some("enum:\"other.schema\".\"Bad.Name\"")
    }));
}

#[test]
fn valid_min_words_allow_and_link_names() {
    expect_none(
        "schemaCatalogPath: schema.json\ntableMinWords: 2\nallow:\n  - {object: 'table:accounts', reason: core entity}\n",
        serde_json::json!({"tables": {"accounts": {}, "order_line_items": {}, "a__b": {}}}),
    );
    let yaml = "\
schemaCatalogPath: schema.json\n\
plural:\n  enabled: true\n  ignorePatterns: ['^link__']\n\
doubleUnderscore:\n  allowPattern: '^link__[a-z0-9]+(_[a-z0-9]+)*__[a-z0-9_]+__[a-z0-9_]+$'\n";
    expect_none(
        yaml,
        serde_json::json!({"tables": {
            "link__accounts__follows__accounts": {},
            "link__account__follow__account": {}
        }}),
    );
}

#[test]
fn valid_column_and_display_name_mismatch() {
    let yaml = "schemaCatalogPath: schema.json\npatterns:\n  column: '^[a-z][a-z0-9_]*$'\n";
    expect_none(
        yaml,
        serde_json::json!({"tables": {"accounts": {"columns": {"display_name": {"dataType": "text"}}}}}),
    );
    expect(
        yaml,
        serde_json::json!({"tables": {"accounts": {"columns": {"displayName": {"dataType": "text"}}}}}),
        "schema.json: column:accounts.displayName: column name does not match pattern ^[a-z][a-z0-9_]*$",
    );
}

const IDX: &str = "index name does not match pattern ^idx_{table}__[a-z0-9_]+$";
const ORDERS: &str = "({table} = orders or an abbreviation such as ordrs)";
const LINES: &str = "({table} = order_line_items or an abbreviation such as ordr_lin_itms)";

#[test]
fn finding_text_table() {
    expect(
        "schemaCatalogPath: schema.json\npatterns:\n  function: '^fn_[a-z0-9_]+$'\n  triggerFunction: '^fn_(reject|update|project|create|lock)_[a-z0-9_]+$'\n",
        trigger_fn("fn_guard_orders_total", "trigger"),
        "schema.json: function:fn_guard_orders_total: trigger function name does not match pattern ^fn_(reject|update|project|create|lock)_[a-z0-9_]+$",
    );
    expect(
        INDEX,
        index("orders", "orders_status_ix", false, false),
        &format!("schema.json: index:orders.orders_status_ix: {IDX} {ORDERS}"),
    );
    let both = "\
schemaCatalogPath: schema.json\n\
patterns:\n  index: '^idx_{table}__[a-z0-9_]+$'\n  uniqueIndex: '^(idx|uq)_{table}__[a-z0-9_]+$'\n\
abbreviations:\n  enabled: true\n";
    expect(
        both,
        index("orders", "uq_orders__status", false, false),
        &format!("schema.json: index:orders.uq_orders__status: {IDX} {ORDERS}"),
    );
    let line = "index name does not match pattern ^idx_{table}__[a-z0-9_]+$";
    for name in [
        "idx_oli__order_id",
        "idx_order_items__order_id",
        "idx_ord_ln_itms__order_id",
    ] {
        expect(
            INDEX,
            index("order_line_items", name, false, false),
            &format!("schema.json: index:order_line_items.{name}: {line} {LINES}"),
        );
    }
    expect(
        "schemaCatalogPath: schema.json\npatterns:\n  index: '^idx_{table}__[a-z0-9_]+$'\n",
        index("orders", "idx_ordrs__status", false, false),
        "schema.json: index:orders.idx_ordrs__status: index name does not match pattern ^idx_{table}__[a-z0-9_]+$ ({table} = orders)",
    );
    expect(
        "schemaCatalogPath: schema.json\ndeniedTokens:\n  - {token: cfg, replacement: configuration}\n",
        table("app_cfg_values"),
        "schema.json: table:app_cfg_values: name uses denied token \"cfg\"; use \"configuration\"",
    );
    expect(
        &format!("{INDEX}deniedTokens:\n  - {{token: cfg, replacement: configuration}}\n"),
        index("orders", "idx_orders__cfg_id", false, false),
        "schema.json: index:orders.idx_orders__cfg_id: name uses denied token \"cfg\"; use \"configuration\"",
    );
    expect(
        "schemaCatalogPath: schema.json\nspelling:\n  acknowledgement: acknowledgment\n",
        serde_json::json!({"tables": {"orders": {"columns": {"acknowledgement_at": {"dataType": "timestamptz"}}}}}),
        "schema.json: column:orders.acknowledgement_at: name spells \"acknowledgement\"; use \"acknowledgment\"",
    );
    expect(
        "schemaCatalogPath: schema.json\nplural:\n  enabled: true\n",
        table("invoice_line"),
        "schema.json: table:invoice_line: table name must end in a plural word; \"line\" is singular",
    );
    expect(
        "schemaCatalogPath: schema.json\nplural:\n  enabled: true\n  objects: [table, enum]\n  nonPluralTokens: [status]\n",
        serde_json::json!({"enums": {"invoice_status": {"values": ["open"]}}}),
        "schema.json: enum:invoice_status: enum name must end in a plural word; \"status\" is singular",
    );
    expect(
        "schemaCatalogPath: schema.json\nplural:\n  enabled: true\n",
        table("user_roles_grants"),
        "schema.json: table:user_roles_grants: only the last word of a table name is plural; \"roles\" is plural",
    );
    expect(
        "schemaCatalogPath: schema.json\nplural:\n  enabled: true\n  irregularPlurals: {person: people}\n",
        table("account_person"),
        "schema.json: table:account_person: table name must end in a plural word; \"person\" is singular (plural: \"people\")",
    );
    expect(
        "schemaCatalogPath: schema.json\ntableMinWords: 2\n",
        table("widgets"),
        "schema.json: table:widgets: table name has 1 word; use at least 2 that name the owner and the thing (for example owner_widgets)",
    );
    let pattern = "^link__[a-z0-9]+(_[a-z0-9]+)*__[a-z0-9_]+__[a-z0-9_]+$";
    expect(
        &format!(
            "schemaCatalogPath: schema.json\ndoubleUnderscore:\n  allowPattern: '{pattern}'\n"
        ),
        table("orders__archive"),
        &format!(
            "schema.json: table:orders__archive: \"__\" is reserved for names matching {pattern}"
        ),
    );
}

#[test]
fn sky_omits_the_suggestion_clause() {
    expect(
        INDEX,
        index("sky", "sky_ix", false, false),
        "schema.json: index:sky.sky_ix: index name does not match pattern ^idx_{table}__[a-z0-9_]+$ ({table} = sky)",
    );
}

#[test]
fn constraint_backed_indexes_are_skipped_unless_configured() {
    expect_none(INDEX, index("orders", "orders_pkey", true, true));
    expect(
        &format!("{INDEX}checkConstraintBackedIndexes: true\n"),
        index("orders", "orders_pkey", true, true),
        &format!("schema.json: index:orders.orders_pkey: {IDX} {ORDERS}"),
    );
}
