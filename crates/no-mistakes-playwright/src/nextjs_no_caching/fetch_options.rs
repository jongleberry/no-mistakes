use super::const_values::ConstScopes;
use oxc_ast::ast::Argument;

mod classify;

pub(super) use classify::{evaluate_summary, summarize_object};

pub(super) const FORCE_CACHE_MESSAGE: &str =
    "fetch cache: \"force-cache\" is disabled; use uncached request-time data";
pub(super) const REVALIDATE_MESSAGE: &str =
    "fetch next.revalidate caching is disabled; use revalidate: 0 or no-store";
pub(super) const TAGS_MESSAGE: &str = "fetch next.tags caching is disabled; remove cache tags";
pub(super) const MAX_UNANALYZABLE_MESSAGE: &str = "fetch caching options are unanalyzable because a later spread or computed key can override cache or next settings; place dynamic spreads before explicit cache options or use static object spreads";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum FieldState<T> {
    #[default]
    Unset,
    PassUnknown,
    Set(T),
    Uncertain,
}

impl<T: Copy> FieldState<T> {
    fn set(&mut self, value: T) {
        *self = Self::Set(value);
    }

    fn apply_unknown_spread(&mut self) {
        *self = match *self {
            Self::Unset | Self::PassUnknown => Self::PassUnknown,
            Self::Set(_) | Self::Uncertain => Self::Uncertain,
        };
    }

    fn merge(&mut self, later: Self) {
        *self = match (*self, later) {
            (_, Self::Set(value)) => Self::Set(value),
            (_, Self::Uncertain) => Self::Uncertain,
            (current, Self::Unset) => current,
            (Self::Unset | Self::PassUnknown, Self::PassUnknown) => Self::PassUnknown,
            (Self::Set(_) | Self::Uncertain, Self::PassUnknown) => Self::Uncertain,
        };
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingValue {
    Banned,
    Safe,
    Dynamic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct NextObjectSummary {
    revalidate: FieldState<SettingValue>,
    tags: FieldState<SettingValue>,
    has_unknown_spread: bool,
    has_computed_key: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NextValue {
    Object(NextObjectSummary),
    Safe,
    Dynamic,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FetchObjectSummary {
    cache: FieldState<SettingValue>,
    next: FieldState<NextValue>,
    revalidate: FieldState<SettingValue>,
    tags: FieldState<SettingValue>,
    has_unknown_spread: bool,
    has_computed_key: bool,
}

impl FetchObjectSummary {
    fn apply_unknown_spread(&mut self) {
        self.invalidate_fields();
        self.has_unknown_spread = true;
    }

    fn apply_computed_key(&mut self) {
        self.invalidate_fields();
        self.has_computed_key = true;
    }

    fn invalidate_fields(&mut self) {
        self.cache.apply_unknown_spread();
        self.next.apply_unknown_spread();
        self.revalidate.apply_unknown_spread();
        self.tags.apply_unknown_spread();
    }

    fn merge(&mut self, later: Self) {
        self.cache.merge(later.cache);
        self.next.merge(later.next);
        self.revalidate.merge(later.revalidate);
        self.tags.merge(later.tags);
        self.has_unknown_spread |= later.has_unknown_spread;
        self.has_computed_key |= later.has_computed_key;
    }
}

pub(super) struct FetchEvaluation {
    pub(super) findings: Vec<&'static str>,
    pub(super) max_unanalyzable: bool,
    pub(super) low_unanalyzable: bool,
}

pub(super) fn resolve_fetch_options(
    argument: &Argument<'_>,
    scopes: &ConstScopes,
) -> Option<FetchObjectSummary> {
    classify::resolve_object_expr(argument.as_expression()?, scopes)
}
