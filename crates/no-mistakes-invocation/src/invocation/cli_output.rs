//! One request owns the right to publish each invocation failure once per stream.
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

const OUTPUT_WAIT: Duration = Duration::from_millis(25);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum State {
    #[default]
    Fresh,
    InFlight,
    Complete,
}

#[derive(Default)]
struct Claim {
    state: Mutex<State>,
    ready: Condvar,
}

#[doc(hidden)]
#[derive(Clone, Default)]
pub struct CliErrorOutput {
    json: Option<Arc<Claim>>,
    stderr: Arc<Claim>,
}

impl CliErrorOutput {
    pub fn new(json: bool) -> Self {
        Self {
            json: json.then(|| Arc::new(Claim::default())),
            stderr: Arc::default(),
        }
    }

    /// Claim a report without waiting; completion-aware callers use report_or_wait.
    pub fn report(&self, error: &anyhow::Error) -> Option<serde_json::Value> {
        self.report_with_wait(error, false)
    }

    /// Give either winning writer a bounded chance to finish before process exit.
    pub fn report_or_wait(&self, error: &anyhow::Error) -> Option<serde_json::Value> {
        self.report_with_wait(error, true)
    }

    fn report_with_wait(&self, error: &anyhow::Error, wait: bool) -> Option<serde_json::Value> {
        let claim = self.json.as_ref()?;
        let report = super::error_report(error)?;
        claim.begin(wait).then_some(report)
    }

    /// The watchdog can race the returning invocation even in plain text mode.
    /// Keep stderr independent of a blocked or failed JSON writer.
    pub fn emit_stderr(&self, error: &anyhow::Error, emit: impl FnOnce()) {
        if !error.is::<super::InvocationError>() {
            emit();
        } else if self.stderr.begin(true) {
            emit();
            self.stderr.complete();
        }
    }

    #[doc(hidden)]
    pub fn complete(&self) {
        if let Some(claim) = &self.json {
            claim.complete();
        }
    }

    /// A failed spawn wrote nothing. Wake a boundary already waiting on this
    /// claim, then give its retry a bounded chance to publish before hard exit.
    pub(super) fn release_and_wait(&self) {
        let Some(claim) = &self.json else { return };
        let mut state = claim
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *state != State::InFlight {
            return;
        }
        *state = State::Fresh;
        claim.ready.notify_all();
        // No claim lock is held during I/O, including an ordinary boundary retry.
        drop(
            claim
                .ready
                .wait_timeout_while(state, OUTPUT_WAIT, |state| *state != State::Complete),
        );
    }
}

impl Claim {
    fn begin(&self, wait: bool) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if wait && *state == State::InFlight {
            state = self
                .ready
                .wait_timeout_while(state, OUTPUT_WAIT, |state| *state == State::InFlight)
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .0;
        }
        if *state == State::Fresh {
            *state = State::InFlight;
            return true;
        }
        false
    }

    fn complete(&self) {
        *self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = State::Complete;
        self.ready.notify_all();
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "cli_output/tests.rs"]
mod tests;
