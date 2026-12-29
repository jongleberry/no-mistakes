use super::model::GeneratedKind;
use super::names::decoded_parts;
use no_mistakes_postgres_sql::schema_state::ColumnTypeUncertainty;
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogColumn {
    pub name: String,
    pub data_type: String,
    pub authored_array_type: Option<String>,
    pub type_uncertainty: Option<ColumnTypeUncertainty>,
    pub nullable: bool,
    pub default_expression: Option<String>,
    pub generated: Option<GeneratedKind>,
    pub generated_expression: Option<String>,
    pub identity: Option<String>,
    pub comment: Option<String>,
    pub ordinal_position: u32,
}

impl CatalogColumn {
    pub fn authored_data_type(&self) -> &str {
        self.authored_array_type
            .as_deref()
            .unwrap_or(&self.data_type)
    }

    fn shadowed_enum_schemas(&self) -> Option<&[String]> {
        self.type_uncertainty
            .as_ref()?
            .possible_schemas
            .shadowed_enum()
    }

    pub fn uncertain_type_owner(&self) -> bool {
        self.shadowed_enum_schemas().is_some()
    }

    /// Whether the authored type can match the requested spelling given the known owner.
    pub fn could_have_type(&self, expected: &str) -> bool {
        if self.data_type.eq_ignore_ascii_case(expected)
            || self
                .authored_array_type
                .as_deref()
                .is_some_and(|alias| alias.eq_ignore_ascii_case(expected))
        {
            return true;
        }
        let Some(uncertainty) = &self.type_uncertainty else {
            return false;
        };
        let Some(schemas) = uncertainty.possible_schemas.shadowed_enum() else {
            return true;
        };
        let actual_base = self.data_type.trim_end_matches("[]");
        let expected_base = expected.trim_end_matches("[]");
        if self.data_type[actual_base.len()..] != expected[expected_base.len()..] {
            return false;
        }
        let actual = decoded_parts(actual_base);
        let required = decoded_parts(expected_base);
        match (actual.as_slice(), required.as_slice()) {
            ([actual], [name]) => actual.eq_ignore_ascii_case(name),
            ([actual], [owner, name]) => {
                actual.eq_ignore_ascii_case(name)
                    && schemas
                        .iter()
                        .any(|schema| schema == "$user" || schema.eq_ignore_ascii_case(owner))
            }
            _ => false,
        }
    }
}

pub(super) fn possible_owner(schemas: &[String], owner: &str) -> bool {
    schemas
        .iter()
        .any(|schema| schema == owner || schema == "$user")
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SnapshotColumn {
    #[serde(default)]
    pub(super) collation: Option<String>,
    /// Required: a missing type must fail the load rather than become `""`.
    pub(super) data_type: String,
    #[serde(skip)]
    pub(super) authored_array_type: Option<String>,
    #[serde(skip)]
    pub(super) type_uncertainty: Option<ColumnTypeUncertainty>,
    #[serde(skip)]
    pub(super) database_type: Option<ObservedColumnType>,
    #[serde(default)]
    pub(super) nullable: bool,
    #[serde(default)]
    pub(super) default_expression: Option<String>,
    #[serde(default)]
    pub(super) generated: Option<String>,
    #[serde(default)]
    pub(super) generated_expression: Option<String>,
    #[serde(default)]
    pub(super) identity: Option<String>,
    #[serde(default)]
    pub(super) comment: Option<String>,
    #[serde(default)]
    pub(super) ordinal_position: u32,
}

#[derive(Debug, Clone)]
pub(super) struct ObservedColumnType {
    pub(super) data_type: String,
    pub(super) comment: Option<String>,
}
