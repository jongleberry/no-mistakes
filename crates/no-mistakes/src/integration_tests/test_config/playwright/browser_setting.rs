use super::shared;
use oxc_ast::ast::Expression;

#[derive(Default, Clone)]
pub(crate) enum BrowserSetting {
    #[default]
    Missing,
    Inherit,
    Override(Option<String>),
}

impl BrowserSetting {
    pub(crate) fn unknown() -> Self {
        Self::Override(None)
    }

    pub(crate) fn is_unknown(&self) -> bool {
        matches!(self, Self::Override(None))
    }

    pub(crate) fn read(value: &Expression<'_>, source: &str, undefined: bool) -> Self {
        if undefined {
            Self::Inherit
        } else {
            Self::Override(shared::optional_string(value, source))
        }
    }

    pub(crate) fn combine(self, direct: Option<Self>) -> Self {
        match self {
            Self::Missing => direct.unwrap_or_default(),
            setting => setting,
        }
    }

    pub(crate) fn into_option(self) -> Option<String> {
        match self {
            Self::Override(value) => value,
            Self::Missing | Self::Inherit => None,
        }
    }

    // A nested reset masks the direct compatibility field. An unreadable
    // override cannot safely fall back to either source.
    pub(crate) fn resolve(self, direct: Option<Self>, root: Option<String>) -> Option<String> {
        match self.combine(direct) {
            Self::Missing | Self::Inherit => root,
            Self::Override(value) => value,
        }
    }
}
