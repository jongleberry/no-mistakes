use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::Duration;

fn phase_slot() -> &'static RwLock<&'static str> {
    static PHASE: OnceLock<RwLock<&'static str>> = OnceLock::new();
    PHASE.get_or_init(|| RwLock::new("command"))
}

/// Record the command phase included in a timeout diagnostic.
pub fn set_timeout_phase(phase: &'static str) {
    *phase_slot()
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = phase;
}

pub(super) fn current_phase() -> &'static str {
    *phase_slot()
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// Parallel evaluations can overlap. Retain the calls still active at expiry
// until the invocation ends, whichever of the watchdog and child wait wins.
static PROBES: Mutex<BTreeMap<u32, String>> = Mutex::new(BTreeMap::new());

pub(in crate::invocation) fn track_probe(pid: u32, label: &str) {
    PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(pid, label.to_owned());
}

pub(in crate::invocation) fn finish_probe(pid: u32, exited: bool) {
    if !exited {
        return;
    }
    let mut probes = PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if super::remaining_timeout().is_ok() {
        probes.remove(&pid);
    }
}

pub(super) fn clear_probes() {
    PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

pub(in crate::invocation) fn timeout_diagnostic(timeout: Duration, phase: &str) -> String {
    if phase == "invocation.lock" {
        return format!(
            "invocation budget of {} milliseconds expired while waiting for another no-mistakes run to release the lock. No analysis started.",
            timeout.as_millis()
        );
    }
    let message = if timeout.subsec_nanos() == 0 {
        format!(
            "command timed out after {} seconds during {phase}",
            timeout.as_secs()
        )
    } else {
        format!(
            "command timed out after {} milliseconds during {phase}",
            timeout.as_millis()
        )
    };
    let probes = PROBES
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if probes.is_empty() {
        return message;
    }
    let mut labels: Vec<_> = probes.values().map(String::as_str).collect();
    labels.sort_unstable();
    format!("{message} while running {}", labels.join(", "))
}
