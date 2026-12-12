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
    pub(super) fn read(value: &Expression<'_>, source: &str, undefined: bool) -> Self {
        if undefined {
            Self::Inherit
        } else {
            Self::Override(shared::optional_string(value, source))
        }
    }

    // A nested reset masks the direct compatibility field. An unreadable
    // override cannot safely fall back to either source.
    pub(crate) fn resolve(self, direct: Option<Self>, root: Option<String>) -> Option<String> {
        let effective = match self {
            Self::Missing => direct.unwrap_or_default(),
            setting => setting,
        };
        match effective {
            Self::Missing | Self::Inherit => root,
            Self::Override(value) => value,
        }
    }
}
