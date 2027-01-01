use super::{SetSpec, Variant};
use std::collections::BTreeSet;

#[derive(Debug, Clone)]
pub struct ImportedField {
    pub module: std::path::PathBuf,
    pub exported: String,
    pub property: String,
}

#[derive(Debug, Default, Clone)]
pub struct LiteralSet {
    pub line: usize,
    /// Last property path location reached before deferring the first import.
    pub exclusion_line: usize,
    /// Explicit module, exported type and field requiring an absence proof.
    pub exclusions: Vec<ImportedField>,
    pub values: BTreeSet<String>,
    pub property_error: Option<&'static str>,
    pub unsupported: BTreeSet<usize>,
}

#[derive(Debug, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub enum Target {
    Alias(String),
    TypeProperty {
        name: String,
        property: String,
        ignore_null: bool,
        ignore_undefined: bool,
        variant: Option<Variant>,
    },
    Object(String),
    StringUnion(String),
    Array(String),
    NestedArray {
        name: String,
        property: String,
    },
    ArrayProperty {
        name: String,
        property: String,
    },
    ObjectKeys(String),
    ObjectProperty {
        name: String,
        property: String,
    },
}

impl Target {
    pub fn name(&self) -> &str {
        match self {
            Self::Alias(name)
            | Self::TypeProperty { name, .. }
            | Self::Object(name)
            | Self::StringUnion(name)
            | Self::NestedArray { name, .. }
            | Self::Array(name)
            | Self::ArrayProperty { name, .. }
            | Self::ObjectKeys(name)
            | Self::ObjectProperty { name, .. } => name,
        }
    }

    pub fn is_type(&self) -> bool {
        matches!(
            self,
            Self::Alias(_) | Self::TypeProperty { .. } | Self::StringUnion(_)
        )
    }

    /// These kinds read module-level declarations only. The others also
    /// accept a declaration in a namespace or function when the module has none.
    pub fn module_level_only(&self) -> bool {
        matches!(
            self,
            Self::Alias(_) | Self::TypeProperty { .. } | Self::Object(_) | Self::NestedArray { .. }
        )
    }

    /// The declaration to write when the configured one cannot be read.
    pub fn expected(&self) -> &'static str {
        match self {
            Self::TypeProperty {
                ignore_undefined: true,
                ..
            } => "top-level object type or interface with a declared string literal property",
            Self::TypeProperty { .. } => {
                "top-level object type or interface with a required string literal property"
            }
            Self::Alias(_) => "top-level string literal type alias",
            Self::Object(_) => "top-level const object with static keys and string literal values",
            Self::StringUnion(_) => "type alias that lists its string literals",
            Self::NestedArray { .. } => {
                "top-level const object with a literal array at the selected key"
            }
            Self::Array(_) => "const array that lists its string literals",
            Self::ArrayProperty { .. } => {
                "const array of object literals with string literal properties"
            }
            Self::ObjectKeys(_) => "const object literal with static keys",
            Self::ObjectProperty { .. } => {
                "const object of object literals with string literal properties"
            }
        }
    }
}

impl SetSpec {
    pub fn literal_key(&self) -> Option<Target> {
        let name = self.target.clone();
        let property = || self.property.clone();
        Some(match self.kind.as_str() {
            "ts-literal-union" if !self.property.is_empty() => Target::TypeProperty {
                name,
                property: property(),
                ignore_null: self.ignore_null,
                ignore_undefined: self.ignore_undefined,
                variant: self.variant.clone(),
            },
            "ts-literal-union" => Target::Alias(name),
            "ts-const-object-values" => Target::Object(name),
            "ts-string-union" => Target::StringUnion(name),
            "ts-array-literal" if !self.property.is_empty() => Target::NestedArray {
                name,
                property: property(),
            },
            "ts-array-literal" => match name.split_once('.') {
                Some((object, key)) => Target::NestedArray {
                    name: object.into(),
                    property: key.into(),
                },
                None => Target::Array(name),
            },
            "ts-const-array-property" => Target::ArrayProperty {
                name,
                property: property(),
            },
            "ts-const-object-keys" => Target::ObjectKeys(name),
            "ts-const-object-property" => Target::ObjectProperty {
                name,
                property: property(),
            },
            _ => return None,
        })
    }

    /// An incomplete declaration proves neither membership nor minimum size.
    pub fn reads_declaration(&self) -> bool {
        self.literal_key().is_some() || self.kind == "sql-enum"
    }
}
