use super::{Frame, Scope, ScopedReads};

pub(super) struct JoinScope {
    outside: Scope,
    reads: ScopedReads,
    escaping_qualifiers: usize,
}

impl JoinScope {
    pub(super) fn begin(frame: &mut Frame) -> Self {
        Self {
            outside: frame.scope.begin_join(),
            reads: ScopedReads::begin(frame),
            escaping_qualifiers: frame.escaping_qualifiers.len(),
        }
    }

    pub(super) fn finish(self, frame: &mut Frame) {
        // Resolve child reads before exposing the alias for the whole join.
        self.reads.finish(frame, Scope::resolve_reads);
        // LATERAL already used its preceding-source snapshot. Later children cannot shadow it.
        frame.join_qualifiers.extend(
            frame
                .escaping_qualifiers
                .split_off(self.escaping_qualifiers),
        );
        frame.scope.finish_join(self.outside);
    }
}
