use no_mistakes_postgres_engine::EmbeddedSqlOptions;

mod evaluate;
mod finding;
mod fragment_ast;
mod fragment_parse;
mod fragments;
mod options;
mod replay;
mod resolve;
#[cfg(test)]
mod tests;
mod verdict;

pub use evaluate::{
    evaluate_statement_file, evaluate_unanalyzable_calls, verdict_checks, StatementEvaluation,
    StatementSiteFinding,
};
pub use finding::{fragment_uncertainty, sql_finding, star_findings};
pub use fragments::{
    evaluate_file_fragments, evaluate_fragments, executed_unresolved_star, ExecutedStarContext,
    FragmentEvaluation,
};
pub use options::{compile_options, CompiledOptions, RuleOptions};
pub use replay::needs_table_facts;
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
