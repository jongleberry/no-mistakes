use super::*;

pub(super) fn expired_command_body() {
    let _serial = crate::invocation::deadline_test_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let limit = Deadline {
        expires_at: clock::now() + Duration::from_secs(30),
        timeout: Duration::from_secs(30),
        owner: Some(std::thread::current().id()),
        committed: false,
    };
    let previous_phase = current_phase();
    set_timeout_phase("command");
    let outcome = DeadlineGuard::install_for_invocation_with_deadline(
        Some(Duration::ZERO),
        Some(std::thread::current().id()),
        Some(limit),
    )
    .map(|guard| {
        // Other tests stream subprocess output concurrently; this deliberately
        // expired test deadline must only affect its owning test thread.
        let foreign_timeout = std::thread::spawn(remaining_timeout).join().unwrap();
        assert_eq!(foreign_timeout.unwrap(), None);
        let result = check_timeout();
        drop(guard);
        result
    });
    set_timeout_phase(previous_phase);
    let error = outcome
        .expect("live invocation limit must allow the command guard")
        .expect_err("zero-duration native command must already be expired");
    assert_eq!(
        error.to_string(),
        "command timed out after 0 seconds during command"
    );
    let expired = Deadline {
        expires_at: clock::now(),
        ..limit
    };
    let error = DeadlineGuard::install_for_invocation_with_deadline(
        Some(Duration::from_secs(1)),
        None,
        Some(expired),
    )
    .err()
    .expect("already-expired invocation must fail before publication");
    assert_eq!(
        error.to_string(),
        "invocation budget of 30 seconds expired while waiting for another no-mistakes run to release the lock. No analysis started. Try again later or increase --invocation-timeout-ms."
    );
}

#[test]
fn expired_probes_survive_child_cleanup_only_for_this_invocation() {
    let _serial = crate::invocation::deadline_test_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let guard = DeadlineGuard::install_for_invocation(
        Some(Duration::from_secs(30)),
        Some(std::thread::current().id()),
    )
    .unwrap();
    track_probe(1, "finished");
    finish_probe(1, true);
    track_probe(2, "dotnet msbuild B.csproj");
    track_probe(3, "dotnet msbuild A.csproj");
    active_deadline()
        .write()
        .unwrap()
        .as_mut()
        .unwrap()
        .expires_at = clock::now().checked_sub(Duration::from_millis(1)).unwrap();
    finish_probe(2, true);
    let error = check_timeout().unwrap_err().to_string();
    assert!(
        error.ends_with("while running dotnet msbuild A.csproj, dotnet msbuild B.csproj"),
        "{error}"
    );
    drop(guard);
    assert!(!timeout_diagnostic(Duration::from_secs(1), "check").contains("msbuild"));
}

#[test]
fn finish_probe_keeps_label_when_process_did_not_exit_before_expiry() {
    let _serial = crate::invocation::deadline_test_lock()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let guard = DeadlineGuard::install_for_invocation(
        Some(Duration::from_secs(30)),
        Some(std::thread::current().id()),
    )
    .unwrap();
    track_probe(4, "dotnet msbuild src/App/App.csproj");
    finish_probe(4, false);
    active_deadline()
        .write()
        .unwrap()
        .as_mut()
        .unwrap()
        .expires_at = clock::now().checked_sub(Duration::from_millis(1)).unwrap();
    let error = check_timeout().unwrap_err().to_string();
    assert!(
        error.ends_with("while running dotnet msbuild src/App/App.csproj"),
        "{error}"
    );
    drop(guard);
}

#[test]
fn lock_watchdog_claims_stderr_without_requesting_a_partial_snapshot() {
    struct UnexpectedSnapshot;

    impl crate::hooks::DiagnosticsObserver for UnexpectedSnapshot {
        fn progress_enabled(&self) -> bool {
            false
        }

        fn render_timeout_stderr(self: Arc<Self>, _: String) {
            panic!("no analysis has started during lock acquisition");
        }

        fn render_progress_signal_stderr(&self) {}
    }

    let output = crate::invocation::CliErrorOutput::new(false);
    watch::report_timeout(
        Duration::from_millis(1500),
        "invocation.lock",
        Some(Arc::new(UnexpectedSnapshot)),
        output.clone(),
    );
    let error = InvocationError::new(InvocationErrorKind::CommandTimeout, "expired")
        .with_phase("invocation.lock")
        .into();
    output.emit_stderr(&error, || panic!("boundary repeated the watchdog error"));
}
