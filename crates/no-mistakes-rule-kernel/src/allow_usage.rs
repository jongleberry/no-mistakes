//! Track every matching allowance across parallel rule evaluations so the final audit can report stale entries.

use std::sync::atomic::{AtomicBool, Ordering};

pub struct AllowUsage(Vec<AtomicBool>);

impl AllowUsage {
    pub fn new(count: usize) -> Self {
        Self((0..count).map(|_| AtomicBool::new(false)).collect())
    }

    pub fn suppress(&self, matches: impl Iterator<Item = bool>) -> bool {
        let mut suppressed = false;
        for (used, matched) in self.0.iter().zip(matches) {
            if matched {
                used.store(true, Ordering::Relaxed);
                suppressed = true;
            }
        }
        suppressed
    }

    pub fn mark(&self, index: usize) {
        self.0[index].store(true, Ordering::Relaxed);
    }

    pub fn unused(&self) -> impl Iterator<Item = usize> + '_ {
        self.0
            .iter()
            .enumerate()
            .filter_map(|(index, used)| (!used.load(Ordering::Relaxed)).then_some(index))
    }
}

/// Per-application reporting inputs threaded through rule scans: how
/// unproven shapes are reported, the custom rule message override, and the
/// usage tracker for exception entries. Bundling keeps scan signatures inside
/// the argument-count lint as usage tracking reaches more rules.
#[derive(Clone, Copy, Default)]
pub struct AuditContext<'a> {
    pub unanalyzable: crate::file_diagnostics::Unanalyzable,
    pub message: Option<&'a str>,
    pub usage: Option<&'a AllowUsage>,
}

impl<'a> AuditContext<'a> {
    pub fn new(
        unanalyzable: crate::file_diagnostics::Unanalyzable,
        message: Option<&'a str>,
        usage: Option<&'a AllowUsage>,
    ) -> Self {
        Self {
            unanalyzable,
            message,
            usage,
        }
    }
}
