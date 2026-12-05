use super::{current, print_stderr, render_timeout_stderr, InvocationObserver};
use std::fmt::Arguments;
use std::sync::Arc;

struct InvocationObserverHook(Arc<InvocationObserver>);

struct NoMistakesDiagnosticsHooks;

impl no_mistakes_invocation::DiagnosticsObserver for InvocationObserverHook {
    fn progress_enabled(&self) -> bool {
        self.0.progress_enabled()
    }

    fn render_timeout_stderr(self: Arc<Self>, message: String) {
        render_timeout_stderr(Some(Arc::clone(&self.0)), message);
    }

    fn render_progress_signal_stderr(&self) {
        self.0.render_progress_signal_stderr();
    }
}

impl no_mistakes_invocation::DiagnosticsHooks for NoMistakesDiagnosticsHooks {
    fn current_observer(&self) -> Option<Arc<dyn no_mistakes_invocation::DiagnosticsObserver>> {
        current().map(|observer| {
            Arc::new(InvocationObserverHook(observer))
                as Arc<dyn no_mistakes_invocation::DiagnosticsObserver>
        })
    }

    fn print_stderr(&self, message: Arguments<'_>) {
        print_stderr(message);
    }

    fn render_timeout_stderr(
        &self,
        observer: Option<Arc<dyn no_mistakes_invocation::DiagnosticsObserver>>,
        message: String,
    ) {
        match observer {
            Some(observer) => observer.render_timeout_stderr(message),
            None => render_timeout_stderr(None, message),
        }
    }
}

static DIAGNOSTICS_HOOKS: NoMistakesDiagnosticsHooks = NoMistakesDiagnosticsHooks;

pub(crate) fn ensure_invocation_hooks_registered() {
    no_mistakes_invocation::register_diagnostics_hooks(&DIAGNOSTICS_HOOKS);
}
