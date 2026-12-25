//! What reads a policy value, and which header sends it because of that.
use super::names::Place;
use crate::csp_allowed_origins::findings::Sender;
use crate::csp_allowed_origins::finite::FiniteExpr;

/// What reads a value.
#[derive(Clone, Default)]
pub(super) struct Uses {
    enforced: bool,
    report_only: bool,
    /// A header whose name cannot be read.
    unknown: bool,
    named: Option<(FiniteExpr, bool)>,
    /// Something other than a header, such as an export or a function call.
    pub(super) other: bool,
}

impl Uses {
    pub(super) fn other() -> Self {
        Self {
            other: true,
            ..Self::default()
        }
    }

    pub(super) fn of(place: &Place) -> Self {
        let mut uses = Self::default();
        match place {
            Place::Enforced => uses.enforced = true,
            Place::Held(Sender::ReportOnly) => uses.report_only = true,
            Place::Held(Sender::Unknown) => uses.unknown = true,
            Place::Held(Sender::Named {
                name, is_header, ..
            }) => {
                uses.named = Some((name.clone(), *is_header));
            }
            Place::Held(Sender::Pair { name, .. }) => uses.named = Some((name.clone(), false)),
        }
        uses
    }

    pub(super) fn merge(&mut self, more: Self) {
        self.enforced |= more.enforced;
        self.report_only |= more.report_only;
        self.unknown |= more.unknown;
        self.other |= more.other;
        self.named = match (self.named.take(), more.named) {
            (Some((left, a)), Some((right, b))) => {
                let both = FiniteExpr::choice(left, right);
                self.unknown |= both.is_none() && (a || b);
                self.other |= both.is_none();
                both.map(|name| (name, a || b))
            }
            (left, right) => left.or(right),
        };
    }

    /// Who sends the value, or `None` when it is judged as enforced: a header
    /// enforces it, or no header is known to read it.
    pub(super) fn sender(self) -> Option<Sender> {
        if self.enforced || !(self.report_only || self.unknown || self.named.is_some()) {
            return None;
        }
        let (report_only, other) = (self.report_only, self.other);
        Some(match self.named {
            _ if self.unknown => Sender::Unknown,
            Some((name, is_header)) => Sender::Named {
                name,
                is_header,
                report_only,
                other,
            },
            None if other => Sender::Unknown,
            None => Sender::ReportOnly,
        })
    }
}
