use sqlparser::tokenizer::{Location, Span};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::explicit_columns) struct FragmentColumnAliasedRelation {
    pub(in crate::explicit_columns) relation: (String, Option<String>),
    pub(in crate::explicit_columns) column_aliases: Vec<String>,
}

#[derive(Debug, Default)]
pub(in crate::explicit_columns) struct OuterScope {
    pub(in crate::explicit_columns) opaque_columns: bool,
    pub(in crate::explicit_columns) ctes: Vec<String>,
    pub(in crate::explicit_columns) mutation_target: Option<(String, Option<String>)>,
    pub(in crate::explicit_columns) relations: Vec<(String, Option<String>)>,
    pub(in crate::explicit_columns) column_aliased_relations: Vec<FragmentColumnAliasedRelation>,
    pub(in crate::explicit_columns) join_aliases: Vec<(String, String)>,
    pub(in crate::explicit_columns) derived_aliases: Vec<String>,
}

#[derive(Debug, Default)]
pub(in crate::explicit_columns) struct FragmentContext {
    pub(in crate::explicit_columns) ctes: Vec<String>,
    pub(in crate::explicit_columns) derived_aliases: Vec<String>,
    pub(in crate::explicit_columns) column_aliased_relations: Vec<FragmentColumnAliasedRelation>,
    pub(in crate::explicit_columns) explicit_columns: Vec<String>,
    pub(in crate::explicit_columns) has_derived_from: bool,
    pub(in crate::explicit_columns) join_aliases: Vec<(String, String)>,
    pub(in crate::explicit_columns) mutation_target: Option<(String, Option<String>)>,
    pub(in crate::explicit_columns) from_relations: Vec<(String, Option<String>)>,
    pub(in crate::explicit_columns) outer_scopes: Vec<OuterScope>,
    pub(in crate::explicit_columns) derived_queries: Vec<Location>,
    pub(in crate::explicit_columns) function_arguments: Vec<(Location, Span)>,
}
