//! What one parsed file contributes to the nesting check.

use super::props::{Kind, Location, UnanalyzableReason};
use crate::fx::FxHashMap;

#[derive(Default)]
pub(crate) struct FileControls {
    /// Nesting that the file proves or cannot prove on its own.
    pub(crate) locations: Vec<Location>,
    pub(crate) components: FxHashMap<String, Component>,
    /// Local binding to `(specifier, imported name)`; `*` is a namespace.
    pub(crate) imports: FxHashMap<String, (String, String)>,
    pub(crate) exports: FxHashMap<String, Export>,
    /// `const A = memo(B)`: rendering `A` renders `B`.
    pub(crate) aliases: FxHashMap<String, String>,
    pub(crate) stars: Vec<String>,
    pub(crate) uses: Vec<Use>,
}

pub(crate) enum Export {
    Local(String),
    From(String, String),
}

/// Where one component renders its own `children`.
#[derive(Default)]
pub(crate) struct Component {
    pub(crate) control: Option<&'static str>,
    pub(crate) uncertain: bool,
    pub(crate) outside: bool,
    /// Components that receive these `children` outside any native control.
    pub(crate) forwards: Vec<Target>,
    /// Advisories to keep when uses in other files cannot be followed.
    pub(crate) unfollowed: Vec<usize>,
}

#[derive(Clone)]
pub(crate) enum Target {
    Local(String),
    Import(String, String),
}

/// The content one JSX use passes to a component.
pub(crate) struct Use {
    pub(crate) target: Target,
    pub(crate) items: Vec<(usize, Item)>,
}

pub(crate) enum Item {
    Control(&'static str),
    Unanalyzable(UnanalyzableReason),
}

impl Item {
    /// The finding for this content inside a proven `outer` control.
    pub(crate) fn inside(&self, outer: &'static str) -> Kind {
        match self {
            Self::Control(inner) => Kind::Nested { inner, outer },
            Self::Unanalyzable(reason) => Kind::Unanalyzable(reason.clone()),
        }
    }
}
