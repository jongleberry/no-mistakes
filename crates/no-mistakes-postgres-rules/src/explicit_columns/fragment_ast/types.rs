#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(in crate::explicit_columns) enum FragmentStarKind {
    #[default]
    Relation,
    ParenthesizedIdent {
        ident: String,
        scope_relations: Vec<String>,
        has_opaque_scope_relation: bool,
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
    pub(in crate::explicit_columns) is_local_derived: bool,
    pub(in crate::explicit_columns) physical_target: bool,
    pub(in crate::explicit_columns) hidden_by_join_alias: bool,
    pub(in crate::explicit_columns) depth: usize,
}

#[derive(Clone, Copy)]
pub(in crate::explicit_columns) struct Scope<'a> {
    pub(in crate::explicit_columns) ctes: &'a [String],
    pub(in crate::explicit_columns) outer_rels: &'a [Rel],
    pub(in crate::explicit_columns) narrow: bool,
}
