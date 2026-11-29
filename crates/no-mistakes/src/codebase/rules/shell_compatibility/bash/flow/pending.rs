use super::{ArrayState, Boundary, Condition, Flow, Guard, Leave, WriteSets};

impl<'a> Flow<'a> {
    pub(super) fn update_pending(
        &mut self,
        words: &[&super::super::super::lex::Word<'a>],
        incoming: Boundary<'a>,
        outgoing: Boundary<'a>,
        (compound, redirected): (bool, bool),
        leave: Leave,
        write_sets: &WriteSets,
    ) {
        if leave.is_leaving() {
            if let Some(guard) = self.pending {
                self.state.set_known(guard.name, ArrayState::Nonempty);
            }
        }
        let eligible = incoming == Boundary::End && !compound && !redirected;
        self.pending = eligible
            .then(|| Guard::parse(words, &self.live_functions))
            .flatten()
            .filter(|guard| {
                matches!(outgoing, Boundary::And | Boundary::Or)
                    && guard.when_empty == (outgoing == Boundary::And)
            });
        self.pending_cond = (eligible && outgoing == Boundary::And)
            .then(|| {
                Condition::from_words(
                    words,
                    &self.live_functions,
                    &write_sets.arithmetic_dependencies,
                )
            })
            .flatten();
        self.incoming = outgoing;
    }
}
