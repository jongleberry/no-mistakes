use super::SetSpec;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_ts_analysis::call_sites::CallSiteFact;
use std::{collections::BTreeSet, path::Path, sync::Arc};

#[derive(Debug, Default, Clone)]
pub struct LiteralSet {
    pub line: usize,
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
        variant: Option<super::Variant>,
    },
    Object(String),
    StringUnion(String),
    Array(String),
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

    /// These two kinds read module-level declarations only. The others also
    /// accept a declaration in a namespace or function when the module has none.
    pub fn module_level_only(&self) -> bool {
        matches!(
            self,
            Self::Alias(_) | Self::TypeProperty { .. } | Self::Object(_)
        )
    }

    /// The declaration to write when the configured one cannot be read.
    pub fn expected(&self) -> &'static str {
        match self {
            Self::TypeProperty { .. } => {
                "top-level object type or interface with a required string literal property"
            }
            Self::Alias(_) => "top-level string literal type alias",
            Self::Object(_) => "top-level const object with static keys and string literal values",
            Self::StringUnion(_) => "type alias that lists its string literals",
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
                variant: self.variant.clone(),
            },
            "ts-literal-union" => Target::Alias(name),
            "ts-const-object-values" => Target::Object(name),
            "ts-string-union" => Target::StringUnion(name),
            "ts-array-literal" => Target::Array(name),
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
    pub(super) fn reads_declaration(&self) -> bool {
        self.literal_key().is_some() || self.kind == "sql-enum"
    }
}

pub struct CallFacts<'a> {
    pub covered: bool,
    pub parse_error: Option<&'a str>,
    pub call_sites: &'a [CallSiteFact],
}

pub struct LiteralFacts<'a> {
    pub error: Option<&'a str>,
    pub set: Option<&'a LiteralSet>,
}

pub trait FiniteSetInputs {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<std::io::Error>>;
    fn parse_yaml_path(&self, path: &Path) -> Result<Arc<serde_yaml::Value>, String>;
    fn parse_json_path(&self, path: &Path) -> Result<Arc<serde_json::Value>, String>;
    fn calls(&self, path: &Path) -> Option<CallFacts<'_>>;
    fn literal_set(&self, path: &Path, key: &Target) -> Option<LiteralFacts<'_>>;
    fn suppress(&self, root: &Path, findings: &mut Vec<RuleFinding>);
    fn record_extraction(&self);
}
