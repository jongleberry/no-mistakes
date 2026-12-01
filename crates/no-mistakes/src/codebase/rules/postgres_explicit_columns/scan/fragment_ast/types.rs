#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::codebase::rules::postgres_explicit_columns::scan) struct FragmentStar {
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) returning: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) physical_target: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) qualifier: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) relation: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) within_function: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) line: usize,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) column: usize,
}

pub(in crate::codebase::rules::postgres_explicit_columns::scan) fn span_pos(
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
pub(in crate::codebase::rules::postgres_explicit_columns::scan) struct Rel {
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) table: String,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) alias: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) join_aliases: Vec<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) is_local_derived: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) physical_target: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) hidden_by_join_alias: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) depth: usize,
}

#[derive(Clone, Copy)]
pub(in crate::codebase::rules::postgres_explicit_columns::scan) struct Scope<'a> {
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) ctes: &'a [String],
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) outer_rels: &'a [Rel],
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) narrow: bool,
}
