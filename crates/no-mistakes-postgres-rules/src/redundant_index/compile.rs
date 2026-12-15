use super::{Options as EvalOptions, RuleOptions};
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use std::collections::BTreeMap;

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub eval: EvalOptions,
    pub narrower_partial_twin_reasons: BTreeMap<String, String>,
}

pub fn compile_options(opts: &RuleOptions) -> CompiledOptions {
    CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        eval: opts.eval_options(),
        narrower_partial_twin_reasons: opts.narrower_partial_twin_reasons.clone(),
    }
}

#[cfg(test)]
mod tests;
