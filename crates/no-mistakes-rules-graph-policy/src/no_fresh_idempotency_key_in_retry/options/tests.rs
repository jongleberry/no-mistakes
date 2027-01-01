use super::{validate, Options, ProducerTarget};

fn parse(yaml: &str) -> Options {
    serde_yaml::from_str(yaml).unwrap()
}

#[test]
fn validates_minimal_and_full_options() {
    let compiled = validate(&parse(
        r#"
retries:
  - module: ./retry
    export: retry
    callbackArgument: 1
    callbackProperty: task
producers:
  - global: crypto.randomUUID
  - module: node:crypto
    export: randomUUID
keyFields: [idempotencyKey]
keyHeaders: [Idempotency-Key]
"#,
    ))
    .unwrap();
    assert_eq!(compiled.retries.len(), 1);
    assert_eq!(compiled.retries[0].callback_argument, 1);
    assert_eq!(
        compiled.retries[0].callback_property.as_deref(),
        Some("task")
    );
    assert_eq!(
        compiled.producers[0],
        ProducerTarget::Global("crypto.randomUUID".into())
    );
    assert!(compiled.matches_field("idempotencyKey"));
    assert!(!compiled.matches_field("idempotencykey"));
    assert!(compiled.matches_header("idempotency-key"));
    assert!(compiled.matches_header("IDEMPOTENCY-KEY"));
}

#[test]
fn rejects_invalid_options() {
    let cases = [
        ("empty retries", "retries: []\nproducers: [{global: crypto.randomUUID}]\nkeyFields: [k]"),
        ("empty producers", "retries: [{module: ./r, export: r}]\nproducers: []\nkeyFields: [k]"),
        ("no keys", "retries: [{module: ./r, export: r}]\nproducers: [{global: crypto.randomUUID}]"),
        ("mixed producer", "retries: [{module: ./r, export: r}]\nproducers: [{global: a.b, module: m, export: e}]\nkeyFields: [k]"),
        ("partial module producer", "retries: [{module: ./r, export: r}]\nproducers: [{module: m}]\nkeyFields: [k]"),
        ("duplicate retry", "retries: [{module: ./r, export: r}, {module: ./r, export: r}]\nproducers: [{global: crypto.randomUUID}]\nkeyFields: [k]"),
        ("duplicate global", "retries: [{module: ./r, export: r}]\nproducers: [{global: crypto.randomUUID}, {global: crypto.randomUUID}]\nkeyFields: [k]"),
        ("duplicate header case", "retries: [{module: ./r, export: r}]\nproducers: [{global: crypto.randomUUID}]\nkeyHeaders: [Idempotency-Key, idempotency-key]"),
        ("bad retry path", "retries: [{module: ./r, export: client..retry}]\nproducers: [{global: crypto.randomUUID}]\nkeyFields: [k]"),
        ("bad producer path", "retries: [{module: ./r, export: r}]\nproducers: [{module: m, export: 'client.'}]\nkeyFields: [k]"),
        ("global whitespace", "retries: [{module: ./r, export: r}]\nproducers: [{global: 'crypto. randomUUID'}]\nkeyFields: [k]"),
        ("duplicate global alias", "retries: [{module: ./r, export: r}]\nproducers: [{global: window.crypto.randomUUID}, {global: crypto.randomUUID}]\nkeyFields: [k]"),
        ("bad global path", "retries: [{module: ./r, export: r}]\nproducers: [{global: 'crypto..randomUUID'}]\nkeyFields: [k]"),
        ("callback arg too large", "retries: [{module: ./r, export: r, callbackArgument: 32}]\nproducers: [{global: crypto.randomUUID}]\nkeyFields: [k]"),
        ("blank callback prop", "retries: [{module: ./r, export: r, callbackProperty: ' '}]\nproducers: [{global: crypto.randomUUID}]\nkeyFields: [k]"),
    ];
    for (name, yaml) in cases {
        assert!(validate(&parse(yaml)).is_err(), "expected error for {name}");
    }
}
