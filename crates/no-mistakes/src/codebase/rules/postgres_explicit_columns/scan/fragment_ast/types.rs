#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::codebase::rules::postgres_explicit_columns::scan) struct FragmentStar {
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) returning: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) physical_target: bool,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) qualifier: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) relation: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) within_function: Option<String>,
    pub(in crate::codebase::rules::postgres_explicit_columns::scan) line: usize,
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
