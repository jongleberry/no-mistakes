use super::{Options, RULE_ID};
use anyhow::Result;
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;

pub struct Selection {
    include: GlobMatcher,
    exclude: GlobMatcher,
    pub schema: PostgresSchemaOptions,
    pub policy: super::CompiledOptions,
}

impl Selection {
    pub fn includes(&self, rel: &str, sql: bool, indexable: bool) -> bool {
        if !self.exclude.is_empty() && self.exclude.is_match(rel) {
            return false;
        }
        if rel.ends_with(".sql") {
            return sql;
        }
        indexable && (self.include.is_empty() || self.include.is_match(rel))
    }
}

pub fn compile_selection(opts: &Options) -> Result<Selection> {
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
    GlobMatcher::new(&opts.sql_include, &format!("{RULE_ID} sqlInclude"))?;
    let sql_include = if opts.sql_include_locked || !opts.sql_include.is_empty() {
        opts.sql_include.clone()
    } else {
        Vec::new()
    };
    Ok(Selection {
        include,
        exclude,
        schema: PostgresSchemaOptions { sql_include },
        policy: super::compile_options(opts)?,
    })
}

#[cfg(test)]
mod tests;
