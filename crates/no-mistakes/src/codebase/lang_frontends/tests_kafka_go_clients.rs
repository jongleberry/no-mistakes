use std::path::PathBuf;

fn saved_go_kafka_client(name: &str) -> crate::codebase::lang_frontends::kafka::Topics {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/lang-frontends/go-kafka-clients/fixture")
        .join(name);
    let sources =
        crate::codebase::lang_frontends::test_support::store_for(std::slice::from_ref(&path));
    crate::codebase::lang_frontends::scan_kafka_file(&path, &sources, &mut Default::default())
        .unwrap()
}

#[test]
fn go_kafka_extended_clients_and_negative_controls() {
    let scan = saved_go_kafka_client("producer.go");
    assert!(scan.unresolved.is_empty());
    let (sent, prod_reads) = (scan.produces, scan.consumes);
    assert_eq!(
        sent,
        [
            "orders.archived",
            "orders.created",
            "orders.direct",
            "orders.grouped",
            "orders.updated",
        ]
    );
    assert!(prod_reads.is_empty());
    let scan = saved_go_kafka_client("consumer.go");
    assert!(scan.unresolved.is_empty());
    let (cons_writes, received) = (scan.produces, scan.consumes);
    assert!(cons_writes.is_empty());
    assert_eq!(
        received,
        [
            "orders.archived",
            "orders.created",
            "orders.direct",
            "orders.grouped",
            "orders.updated",
        ]
    );
    let scan = saved_go_kafka_client("aliased.go");
    assert!(scan.unresolved.is_empty());
    let (aliased_sent, aliased_received) = (scan.produces, scan.consumes);
    assert_eq!(aliased_sent, ["orders.aliased", "orders.franz"]);
    assert_eq!(aliased_received, ["orders.aliased", "orders.franz"]);
    let scan = saved_go_kafka_client("nats.go");
    assert!(scan.unresolved.is_empty());
    let (nats_sent, nats_received) = (scan.produces, scan.consumes);
    assert!(nats_sent.is_empty());
    assert!(nats_received.is_empty());
}

#[test]
fn go_kafka_bridge_resolves_only_imported_clients() {
    let scan = saved_go_kafka_client("bridge.go");
    assert!(scan.produces.is_empty());
    assert_eq!(scan.consumes, ["orders.direct", "orders.grouped"]);
    assert_eq!(scan.unresolved, [(17, "orders.updated".to_string())]);
}

#[test]
fn go_kafka_bridge_warns_without_inventing_a_worker() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/lang-frontends/go-kafka-clients/fixture")
        .canonicalize()
        .unwrap();
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    assert!(
        report
            .diagnostics
            .iter()
            .any(|note| note.file == "bridge.go"
                && note.line == 17
                && note.message.contains("receiver of .Subscribe")),
        "{:?}",
        report.diagnostics
    );
    let mut workers: Vec<_> = report
        .edges
        .iter()
        .filter(|edge| edge.to == "bridge.go")
        .map(|edge| edge.from.as_str())
        .collect();
    workers.sort_unstable();
    assert_eq!(workers, ["default#orders.direct", "default#orders.grouped"]);
    assert!(report.check.is_empty(), "{:?}", report.check);
}

#[test]
fn go_kafka_collection_elements_and_default_produce_topic() {
    let expected = [
        "orders.array",
        "orders.batch",
        "orders.default",
        "orders.map",
        "orders.nested",
        "orders.pointer",
    ];
    let batch = saved_go_kafka_client("batches.go");
    assert_eq!(batch.produces, expected);
    assert!(batch.consumes.is_empty());
    assert!(batch.unresolved.is_empty());

    let readers = saved_go_kafka_client("readers.go");
    assert_eq!(readers.consumes, expected);
    assert!(readers.produces.is_empty());
    assert!(readers.unresolved.is_empty());
}

fn assert_go_workers(file: &str, expected: &[&str], warnings: &[usize]) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/lang-frontends/go-kafka-fields/fixture")
        .canonicalize()
        .unwrap();
    let report = crate::queue::analyze_project(&root, None, &[]).unwrap();
    let mut workers: Vec<_> = report
        .edges
        .iter()
        .filter(|edge| edge.to == file)
        .map(|edge| edge.from.as_str())
        .collect();
    workers.sort_unstable();
    assert_eq!(workers, expected);
    let lines: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|note| note.file == file)
        .map(|note| note.line)
        .collect();
    assert_eq!(lines, warnings);
}

#[test]
fn go_kafka_fields_across_package_files() {
    assert_go_workers("worker.go", &["default#orders.created"], &[8]);
}

#[test]
fn go_kafka_fields_distinguish_same_named_non_client() {
    assert_go_workers("local.go", &["default#orders.local"], &[]);
}

#[test]
fn go_kafka_fields_short_initializer() {
    assert_go_workers("short.go", &["default#orders.short"], &[]);
}

#[test]
fn go_kafka_fields_var_initializer() {
    assert_go_workers("var.go", &["default#orders.var"], &[]);
}

#[test]
fn go_kafka_fields_review_method() {
    assert_go_workers("methods/run.go", &[], &[7]);
}

#[test]
fn go_kafka_fields_review_alias() {
    assert_go_workers("alias.go", &[], &[8]);
}

#[test]
fn go_kafka_fields_review_wrapper() {
    assert_go_workers("wrapper.go", &[], &[8]);
}

#[test]
fn go_kafka_fields_review_value() {
    assert_go_workers("value.go", &["default#orders.value"], &[]);
}

#[test]
fn go_kafka_fields_review_pointer() {
    assert_go_workers("pointer.go", &["default#orders.pointer"], &[]);
}
