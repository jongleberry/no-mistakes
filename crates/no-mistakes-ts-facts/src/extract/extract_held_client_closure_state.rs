use super::super::extract_held_client_closure_scan::{return_arm_span, Guard};
use super::super::extract_held_client_flow_exits::Exit;
use oxc_ast::ast::Statement;
use oxc_span::GetSpan;

#[derive(Clone)]
pub(in crate::extract) struct PendingExit {
    pub(in crate::extract) kind: Exit,
    pub(in crate::extract) end: u32,
}

impl PendingExit {
    pub(in crate::extract) fn throw(stmt: &Statement<'_>) -> Self {
        Self {
            kind: Exit::Throw,
            end: stmt.span().end,
        }
    }

    pub(in crate::extract) fn throw_unknown() -> Self {
        Self {
            kind: Exit::Throw,
            end: 0,
        }
    }

    pub(in crate::extract) fn statement(stmt: &Statement<'_>) -> Self {
        Self {
            kind: Exit::from_statement(stmt),
            end: stmt.span().end,
        }
    }
}

#[derive(Clone, Default)]
pub(in crate::extract) struct PathState {
    pub(in crate::extract) released: bool,
    pub(in crate::extract) calls: Vec<u32>,
    pub(in crate::extract) regions: Vec<(u32, u32)>,
    pub(in crate::extract) exited: Vec<(u32, u32)>,
    pub(in crate::extract) pending: Vec<PendingExit>,
    pub(in crate::extract) last_release: u32,
}

impl PathState {
    /// A branch that releases before its final `return` may still carry a
    /// replaced client. Writes before a `break`/`continue` can escape the
    /// branch, while writes after every such exit remain confined to the
    /// returning path.
    pub(in crate::extract) fn note_exit(&mut self, arm: &Statement<'_>, guard: &Guard<'_>) {
        if self.last_release != 0 {
            return;
        }
        let Some((start, end)) = return_arm_span(arm, guard) else {
            return;
        };
        let start = self
            .pending
            .iter()
            .filter(|exit| matches!(exit.kind, Exit::Break(_) | Exit::Continue(_)))
            .fold(start, |start, exit| start.max(exit.end));
        if start < end {
            self.exited.push((start, end));
        }
    }

    pub(in crate::extract) fn branch(&self) -> Self {
        Self {
            released: self.released,
            ..Self::default()
        }
    }

    pub(in crate::extract) fn merge(&mut self, other: Self) {
        self.released &= other.released;
        self.absorb(other);
    }

    pub(in crate::extract) fn absorb(&mut self, other: Self) {
        self.calls.extend(other.calls);
        self.regions.extend(other.regions);
        self.exited.extend(other.exited);
        self.pending.extend(other.pending);
        self.last_release = self.last_release.max(other.last_release);
    }
}
