use no_mistakes_postgres_sql::statements::SqlStarColumnAliasedRelation;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::explicit_columns) struct FragmentScopeLevel {
    pub(in crate::explicit_columns) relations: Vec<String>,
    pub(in crate::explicit_columns) column_aliased_relations: Vec<SqlStarColumnAliasedRelation>,
    pub(in crate::explicit_columns) explicit_columns: Vec<String>,
    pub(in crate::explicit_columns) has_opaque: bool,
}

impl FragmentScopeLevel {
    pub(in crate::explicit_columns) fn is_empty(&self) -> bool {
        self.relations.is_empty()
            && self.column_aliased_relations.is_empty()
            && self.explicit_columns.is_empty()
            && !self.has_opaque
    }

    pub(in crate::explicit_columns) fn into_levels(self) -> Vec<Self> {
        if self.is_empty() {
            Vec::new()
        } else {
            vec![self]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::explicit_columns) enum FragmentStarKind {
    #[default]
    Relation,
    ParenthesizedIdent {
        ident: String,
        scope_levels: Vec<FragmentScopeLevel>,
        matched_local_non_base: bool,
        needs_ctx_fallback: bool,
    },
    StaticCast,
    UnrecognizedExpr,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::explicit_columns) struct FragmentStar {
    pub(in crate::explicit_columns) returning: bool,
    pub(in crate::explicit_columns) physical_target: bool,
    pub(in crate::explicit_columns) qualifier: Option<String>,
    pub(in crate::explicit_columns) relation: Option<String>,
    pub(in crate::explicit_columns) within_function: Option<String>,
    pub(in crate::explicit_columns) line: usize,
    pub(in crate::explicit_columns) column: usize,
    pub(in crate::explicit_columns) kind: FragmentStarKind,
}

pub(in crate::explicit_columns) fn span_pos(
    loc: sqlparser::tokenizer::Location,
    fallback: (usize, usize),
) -> (usize, usize) {
    if loc.line > 0 {
        (loc.line as usize, (loc.column as usize).max(1))
    } else {
        fallback
    }
}

#[derive(Clone)]
pub(in crate::explicit_columns) struct Rel {
    pub(in crate::explicit_columns) table: String,
    pub(in crate::explicit_columns) alias: Option<String>,
    pub(in crate::explicit_columns) join_aliases: Vec<String>,
    pub(in crate::explicit_columns) explicit_columns: Vec<String>,
    pub(in crate::explicit_columns) has_column_aliases: bool,
    pub(in crate::explicit_columns) is_local_derived: bool,
    pub(in crate::explicit_columns) is_opaque: bool,
    pub(in crate::explicit_columns) physical_target: bool,
    pub(in crate::explicit_columns) hidden_by_join_alias: bool,
    pub(in crate::explicit_columns) depth: usize,
}

pub(super) fn alias_columns(alias: Option<&sqlparser::ast::TableAlias>) -> Vec<String> {
    alias
        .map(|a| {
            a.columns
                .iter()
                .map(|c| no_mistakes_postgres_sql::idents::ident_key(&c.name))
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn opaque_derived_rel(alias: Option<&sqlparser::ast::TableAlias>) -> Rel {
    Rel {
        table: String::new(),
        alias: alias.map(|a| super::ident_ref(&a.name)),
        join_aliases: Vec::new(),
        explicit_columns: alias_columns(alias),
        has_column_aliases: false,
        is_local_derived: true,
        is_opaque: true,
        physical_target: false,
        hidden_by_join_alias: false,
        depth: 0,
    }
}

#[derive(Clone, Copy)]
pub(in crate::explicit_columns) struct Scope<'a> {
    pub(in crate::explicit_columns) ctes: &'a [String],
    pub(in crate::explicit_columns) outer_rels: &'a [Rel],
    pub(in crate::explicit_columns) narrow: bool,
}
