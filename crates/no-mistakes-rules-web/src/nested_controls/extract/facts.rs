//! What one parsed file contributes to the nesting check.

use super::interactive::{Interactive, UncertainInteractive};
use super::props::{Kind, Location, UnanalyzableReason};
use super::Render;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(crate) struct FileControls {
    pub(crate) label_fields: FxHashMap<String, FxHashSet<String>>,
    /// Render trees under a control, expanded later against the module graph.
    pub(crate) rendered: Vec<(usize, Item, super::props::Ancestor)>,
    /// Nesting that the file proves or cannot prove on its own.
    pub(crate) locations: Vec<Location>,
    pub(crate) formatters: FxHashSet<String>,
    pub(crate) components: FxHashMap<String, Component>,
    /// Local binding to `(specifier, imported name)`; `*` is a namespace.
    pub(crate) imports: FxHashMap<String, (String, String)>,
    pub(crate) jsx_reads: FxHashMap<Target, Option<usize>>,
    pub(crate) exports: FxHashMap<String, Export>,
    /// Factory results and type-only bindings: what they render cannot be proven.
    pub(crate) opaque: FxHashSet<String>,
    /// `const A = memo(B)`: rendering `A` may render `B`.
    pub(crate) aliases: FxHashMap<String, String>,
    pub(crate) stars: Vec<String>,
    pub(crate) uses: Vec<Use>,
    /// Bindings used as values, in forms whose renders are not followed.
    pub(crate) values: FxHashSet<Target>,
    /// Modules loaded by `import()` or `require()`.
    pub(crate) loaded: Vec<Loaded>,
    /// Non-literal `import()` or `require()` calls (line and literal template prefix).
    pub(crate) dynamic_loads: Vec<DynamicLoad>,
}

pub(crate) struct DynamicLoad {
    pub(crate) line: usize,
    pub(crate) prefix: Option<String>,
}

pub(crate) struct Loaded {
    pub(crate) specifier: String,
    /// Named exports picked at the load site; empty for a bare load.
    pub(crate) names: Vec<String>,
}

pub(crate) enum Export {
    Local(String),
    From(String, String),
    /// `export * as UI from "./ui"`.
    Namespace(String),
}

/// Where one component renders its own `children`.
#[derive(Default)]
pub(crate) struct Component {
    pub(crate) output: Option<Render>,
    pub(crate) default: Option<Render>,
    pub(crate) control: Option<&'static str>,
    pub(crate) uncertain: bool,
    pub(crate) outside: bool,
    /// Components that receive these `children` outside any native control.
    pub(crate) forwards: Vec<Target>,
    /// Advisories to keep when a use cannot be followed.
    pub(crate) unfollowed: Vec<usize>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum Target {
    Local(String),
    /// `(specifier, imported name)`.
    Import(String, String),
    /// `(specifier, imported namespace, member)`: `<UI.Button>`.
    Member(String, String, String),
}

/// The content one JSX use passes to a component.
pub(crate) struct Use {
    pub(crate) target: Target,
    pub(crate) items: Vec<(usize, Item)>,
}

#[derive(Clone)]
pub(crate) enum Item {
    Rendered(Render, UnanalyzableReason),
    Control(&'static str),
    Interactive(Interactive),
    UncertainInteractive(UncertainInteractive),
    Unanalyzable(UnanalyzableReason),
    UnanalyzableUnlessInteractive(UnanalyzableReason),
}

impl Item {
    /// The finding for this content inside a proven `outer` control.
    pub(crate) fn inside(&self, outer: &'static str, check_interactive: bool) -> Option<Kind> {
        match self {
            Self::Control(inner) => Some(Kind::Nested { inner, outer }),
            Self::Interactive(inner) => check_interactive.then_some(Kind::NestedInteractive {
                inner: *inner,
                outer,
            }),
            Self::UncertainInteractive(u) => check_interactive.then_some(Kind::Unanalyzable(
                UnanalyzableReason::UncertainInteractive(*u),
            )),
            Self::UnanalyzableUnlessInteractive(reason) => {
                (!check_interactive).then(|| Kind::Unanalyzable(reason.clone()))
            }
            Self::Rendered(_, reason) | Self::Unanalyzable(reason) => {
                Some(Kind::Unanalyzable(reason.clone()))
            }
        }
    }

    /// The advisory for this content inside a component that may render a control.
    pub(crate) fn possible(&self, check_interactive: bool) -> Option<Kind> {
        match self {
            Self::Control(_) => Some(Kind::Unanalyzable(UnanalyzableReason::UncertainPlacement)),
            Self::Interactive(_) => check_interactive.then_some(Kind::Unanalyzable(
                UnanalyzableReason::UncertainInteractivePlacement,
            )),
            Self::UncertainInteractive(u) => check_interactive.then_some(Kind::Unanalyzable(
                UnanalyzableReason::UncertainInteractive(*u),
            )),
            Self::UnanalyzableUnlessInteractive(reason) => {
                (!check_interactive).then(|| Kind::Unanalyzable(reason.clone()))
            }
            Self::Rendered(_, reason) | Self::Unanalyzable(reason) => {
                Some(Kind::Unanalyzable(reason.clone()))
            }
        }
    }
}
