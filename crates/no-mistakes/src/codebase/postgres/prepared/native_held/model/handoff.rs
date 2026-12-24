//! What a Go helper does with a connection that it receives.
use std::collections::BTreeMap;
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Effect {
    Keeps,
    /// A `defer` gives it back, so it is held for as long as the helper runs.
    ReleasesAtReturn,
    /// It is given back on every path, at a point inside the helper.
    ReleasesDuring,
    /// It may be given back, or it goes where the helper cannot be followed.
    Unknown,
}

/// Whether the helper still holds the connection when it makes its requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Requests {
    /// No request is seen.
    None,
    /// At least one request cannot come after a release or an unread use.
    Held,
    /// Every request comes after a release.
    Released,
    Unsure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Param {
    pub(crate) effect: Effect,
    pub(crate) requests: Requests,
}

/// For each function of a package, what it does with each parameter.
pub(crate) type Handoffs = Rc<BTreeMap<String, Vec<Param>>>;
