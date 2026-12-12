use super::SqlQualifiedName;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaFunctionRef {
    pub name: SqlQualifiedName,
    pub argument_types: Option<Vec<String>>,
    /// The extracted call is a syntactic `count(*)` in a view definition.
    pub count_star: bool,
    pub(crate) argument_count: Option<usize>,
    pub(crate) unsupported_count_syntax: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlSchemaCreateFunction {
    pub(crate) volatile: bool,
    pub target: SqlSchemaFunctionRef,
    pub(crate) defaulted_inputs: usize,
    pub arguments: Vec<crate::schema_state::SchemaFunctionArgument>,
    pub argument_and_result_types: Vec<String>,
    pub(crate) signature_type_names: Vec<Option<SqlQualifiedName>>,
    pub(crate) body_type_names: std::collections::BTreeSet<SqlQualifiedName>,
    pub definition: String,
    pub body: Option<String>,
    pub(crate) body_calls: Vec<SqlSchemaFunctionRef>,
    pub(crate) body_calls_incomplete: bool,
    pub(crate) body_types: Vec<String>,
    pub(crate) body_relations: Vec<SqlQualifiedName>,
    pub(crate) body_relations_complete: bool,
    pub language: Option<String>,
    pub returns_set: bool,
    pub replace: bool,
}
