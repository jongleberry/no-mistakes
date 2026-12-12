//! Canonical enum identity is `(schema, exact name)`; its string key depends on the
//! output schema. A bare exact pg_catalog type name or unquoted SQL alias is a
//! built-in spelling; a quoted alias can still name an enum.
use super::names;
use no_mistakes_postgres_sql::idents::pg_quote_ident;
use no_mistakes_postgres_sql::schema_state::{
    catalog_name_for_display_type, is_builtin_format_type, is_catalog_builtin_type_name,
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::catalog) struct EnumTypeKey {
    schema: String,
    name: String,
}

impl EnumTypeKey {
    pub(in crate::catalog) fn new(schema: &str, name: &str) -> Self {
        Self {
            schema: schema.to_string(),
            name: name.to_string(),
        }
    }

    pub(in crate::catalog) fn parse(key: &str, default_schema: &str) -> Self {
        let (qualifier, bare) = names::split_key(key);
        Self::new(qualifier.as_deref().unwrap_or(default_schema), &bare)
    }

    pub(in crate::catalog) fn parse_type_spelling(
        spelling: &str,
        default_schema: &str,
    ) -> Option<Self> {
        let (qualifier, bare) = names::split_name(spelling);
        if qualifier.is_none() && bare_type_spelling_is_builtin(spelling) {
            return None;
        }
        Some(Self::new(
            qualifier.as_deref().unwrap_or(default_schema),
            &bare,
        ))
    }

    pub(in crate::catalog) fn schema(&self) -> &str {
        &self.schema
    }

    pub(in crate::catalog) fn name(&self) -> &str {
        &self.name
    }

    pub(in crate::catalog) fn render(&self, selected_schema: Option<&str>) -> String {
        let bare = pg_quote_ident(&self.name);
        if selected_schema == Some(self.schema.as_str())
            && !is_catalog_builtin_type_name(&self.name)
        {
            bare
        } else {
            format!("{}.{}", pg_quote_ident(&self.schema), bare)
        }
    }
}

pub(in crate::catalog) fn type_spelling_is_builtin(spelling: &str) -> bool {
    names::split_name(spelling).0.is_none() && bare_type_spelling_is_builtin(spelling)
}

fn bare_type_spelling_is_builtin(spelling: &str) -> bool {
    let part = names::parts(spelling).pop().unwrap_or_default();
    let name = names::normalize_identifier(&part);
    if is_catalog_builtin_type_name(&name) {
        return true;
    }
    let quoted = part.starts_with('"') && part.ends_with('"') && part.len() >= 2;
    !quoted
        && (is_builtin_format_type(&name)
            || catalog_name_for_display_type(&name) != name.as_str()
            || matches!(name.as_str(), "int" | "dec" | "decimal" | "float"))
}

#[cfg(test)]
mod tests;
