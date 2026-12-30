use super::*;
#[test]
fn postgres_source_task_accepts_batches_without_repository_invocation_options() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/schema.sql"
    ));
    let input = serde_json::to_vec(&serde_json::json!([{"sql":sql}])).unwrap();
    let mut task = PureJsonTask::new(
        Buffer::from(input),
        crate::postgres_source::parse_postgres_sql_json_impl,
    );
    let output = task.compute().unwrap();
    // resolve does not access its environment: pure transport returns the worker buffer.
    let output = task
        .resolve(Env::from_raw(std::ptr::null_mut()), output)
        .unwrap();
    let result: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(result[0]["schemaVersion"], 1);
    let mut invalid = PureJsonTask::new(
        Buffer::from(b"[".to_vec()),
        crate::postgres_source::parse_postgres_sql_json_impl,
    );
    assert!(invalid.compute().is_err());
    let mut invalid_utf8 = PureJsonTask::new(
        Buffer::from(
            include_bytes!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/napi/derived-resolve-fact-parity/invalid-utf8.ts"
            ))
            .to_vec(),
        ),
        crate::postgres_source::parse_postgres_sql_json_impl,
    );
    assert!(invalid_utf8.compute().is_err());
}

#[test]
fn pure_task_returns_spawn_error_without_running_analysis_inline() {
    let mut ran = false;
    let error = compute_pure_with_spawner(
        br#"{}"#,
        |_| {
            ran = true;
            Ok("{}".to_string())
        },
        |_, _| {
            Err(std::io::Error::new(
                std::io::ErrorKind::WouldBlock,
                "spawn refused",
            ))
        },
    )
    .expect_err("spawn error must reject N-API promise");
    assert!(
        error
            .reason
            .contains("failed to start analysis worker thread"),
        "{}",
        error.reason
    );
    assert!(error.reason.contains("spawn refused"), "{}", error.reason);
    assert!(!ran, "analysis must not fall back to the caller stack");
}

#[test]
fn pure_task_propagates_analysis_panics() {
    let result = std::panic::catch_unwind(|| {
        compute_pure_with_spawner(
            br#"{}"#,
            |_| panic!("boom"),
            no_mistakes::invocation::stack::spawn_analysis_thread,
        )
    });
    let payload = result.expect_err("panic should propagate");
    assert_eq!(payload.downcast_ref::<&str>(), Some(&"boom"));
}
