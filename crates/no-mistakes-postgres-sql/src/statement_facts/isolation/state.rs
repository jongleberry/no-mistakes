use super::SqlIsolation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct State {
    pub(super) active: Option<SqlIsolation>,
    pub(super) active_from_session: bool,
    pub(super) implicit: bool,
    pub(super) inherited_override: Option<SqlIsolation>,
    pub(super) session: SqlIsolation,
    pub(super) committed_session: SqlIsolation,
    pub(super) start_session: Option<SqlIsolation>,
    pub(super) ended_transaction: bool,
}

impl State {
    pub(super) fn change_session(&mut self, level: SqlIsolation, batch: bool) {
        if batch && self.ended_transaction && self.active.is_none() {
            self.active = Some(self.committed_session);
            self.start_session = Some(self.committed_session);
            self.implicit = true;
        }
        if !batch && self.active.is_none() {
            self.committed_session = level;
        }
        self.session = level;
    }

    pub(super) fn finish(&mut self, chain: bool) -> Option<SqlIsolation> {
        self.implicit = false;
        if chain {
            self.start_session = Some(self.session);
            return if self.active_from_session {
                self.inherited_override
            } else {
                self.active.or(self.inherited_override)
            };
        }
        self.ended_transaction = true;
        self.inherited_override = None;
        self.active = None;
        self.active_from_session = false;
        self.start_session = None;
        Some(SqlIsolation::Unknown)
    }

    pub(super) fn ends_call_transaction(self) -> bool {
        self.ended_transaction && (self.active.is_none() || self.implicit)
    }

    pub(super) fn has_explicit_transaction(self) -> bool {
        self.active.is_some() && !self.implicit
    }

    pub(super) fn current_default(self, batch: bool) -> SqlIsolation {
        if batch && !self.ended_transaction {
            self.committed_session
        } else {
            self.session
        }
    }

    pub(super) fn isolation(self, inherited: Option<SqlIsolation>, batch: bool) -> SqlIsolation {
        let before_begin = if !self.ended_transaction && (batch || inherited.is_some()) {
            self.inherited_override.or(inherited)
        } else {
            None
        };
        let effective = if self.active_from_session {
            before_begin.or(self.active)
        } else {
            self.active.or(before_begin)
        };
        effective.unwrap_or_else(|| self.current_default(batch))
    }
}
