use no_mistakes_postgres_engine::EmbeddedSqlOptions;

mod finding;
mod fragment_ast;
mod fragment_parse;
mod fragments;
#[cfg(test)]
mod tests;
mod verdict;

pub use finding::{fragment_uncertainty, sql_finding, star_findings};
pub use fragments::{
    evaluate_fragments, executed_unresolved_star, ExecutedStarContext, FragmentEvaluation,
};
pub use verdict::judge;

pub const RULE_ID: &str = "postgres-explicit-columns";

pub struct StarPolicy {
    pub embedded: EmbeddedSqlOptions,
    pub max_columns: u32,
    pub relations: Vec<String>,
    pub whole_row_functions: Vec<String>,
    pub check_returning: bool,
}

impl StarPolicy {
    fn allows_whole_row(&self, function: Option<&str>) -> bool {
        function.is_some_and(|function| {
            self.whole_row_functions
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(function))
        })
    }
}
