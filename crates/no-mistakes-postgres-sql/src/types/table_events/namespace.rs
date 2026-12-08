use crate::idents::relation_suffix_key;
use std::borrow::Cow;

/// Search-path evidence available when replaying an unqualified CREATE.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SqlCreationNamespace {
    #[default]
    Ambient,
    Single(String),
    Ordered(Vec<String>),
    Unresolved,
}

impl SqlCreationNamespace {
    pub fn schema<'a>(&'a self, declared: Option<&'a str>) -> Option<&'a str> {
        match self {
            Self::Ambient => declared,
            Self::Single(schema) => Some(schema),
            Self::Ordered(_) | Self::Unresolved => None,
        }
    }

    /// Scope an unqualified mutation when a search-path change is known.
    pub fn mutation_key<'a>(
        scope: Option<&Self>,
        key: &'a str,
        declared: Option<&str>,
        mut exists: impl FnMut(&str) -> bool,
    ) -> Option<Cow<'a, str>> {
        let Some(scope) = scope.filter(|_| relation_suffix_key(key) == key) else {
            return Some(Cow::Borrowed(key));
        };
        let temporary = format!("pg_temp.{key}");
        let explicit_temp = matches!(scope, Self::Ordered(schemas) if schemas.iter().any(|schema| schema == "pg_temp"));
        if !explicit_temp && exists(&temporary) {
            return Some(Cow::Owned(temporary));
        }
        if let Self::Ordered(schemas) = scope {
            return schemas
                .iter()
                .map(|schema| format!("{schema}.{key}"))
                .find(|candidate| exists(candidate))
                .map(Cow::Owned);
        }
        if matches!(scope, Self::Ambient) && declared.is_none() {
            return Some(Cow::Borrowed(key));
        }
        scope
            .schema(declared)
            .map(|schema| Cow::Owned(format!("{schema}.{key}")))
    }
}
