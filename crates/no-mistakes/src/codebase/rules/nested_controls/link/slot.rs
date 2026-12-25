//! Where a component puts its `children`, over all its render paths.

/// What a component is proven to put around its `children`.
pub(in super::super) enum Slot {
    /// No native control is known to surround them.
    Open,
    Inside(&'static str),
    /// Some of its render paths put them in a control, or might.
    Possible,
}

#[derive(Default)]
pub(super) struct Placements {
    pub(super) control: Option<&'static str>,
    pub(super) uncertain: bool,
    pub(super) outside: bool,
}

impl Placements {
    pub(super) fn add(&mut self, other: Self) {
        self.control = self.control.or(other.control);
        self.uncertain |= other.uncertain;
        self.outside |= other.outside;
    }

    pub(super) fn slot(&self) -> Slot {
        match self.control {
            None if !self.uncertain => Slot::Open,
            Some(tag) if !self.uncertain && !self.outside => Slot::Inside(tag),
            _ => Slot::Possible,
        }
    }
}
