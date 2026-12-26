use super::{PostgresSqlIdentifier, PostgresSqlName, PostgresSqlSpan, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PostgresSqlQueryRelation {
    pub id: usize,
    pub scope_id: usize,
    pub kind: PostgresSqlQueryRelationKind,
    pub name: Option<PostgresSqlName>,
    pub alias: Option<PostgresSqlIdentifier>,
    pub column_aliases: Vec<PostgresSqlIdentifier>,
    pub cte_id: Option<usize>,
    pub subquery_scope_id: Option<usize>,
    pub members: Vec<usize>,
    pub lateral: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub with_ordinality: Option<bool>,
    pub span: Option<PostgresSqlSpan>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PostgresSqlQueryRelationKind {
    Table,
    Cte,
    Derived,
    Joined,
    Unnest,
    Unsupported,
}
