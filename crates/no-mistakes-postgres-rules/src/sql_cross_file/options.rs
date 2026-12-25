use anyhow::Result;
use no_mistakes_postgres_engine::EmbeddedSqlOptions;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub finite_domain_assertions: Vec<FiniteDomainAssertion>,
    pub identifier_validators: Vec<IdentifierValidator>,
    pub identifier_sources: Vec<IdentifierSource>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FiniteDomainAssertion {
    pub name: String,
    pub argument: usize,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentifierValidator {
    pub module: Option<String>,
    pub name: String,
    pub argument: usize,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdentifierSource {
    pub module: Option<String>,
    pub name: String,
}

pub struct CompiledOptions {
    pub include: GlobMatcher,
    pub exclude: GlobMatcher,
    pub embedded: EmbeddedSqlOptions,
    rust_sqlx: bool,
    pub finite_domain_assertions: Vec<FiniteDomainAssertion>,
    pub identifier_validators: Vec<IdentifierValidator>,
    pub identifier_sources: Vec<IdentifierSource>,
}

impl CompiledOptions {
    pub fn includes(&self, rel: &str) -> bool {
        let excluded = !self.exclude.is_empty() && self.exclude.is_match(rel);
        let path = std::path::Path::new(rel);
        !excluded
            && (no_mistakes_ts_facts::extract::is_indexable(path) || self.rust_sqlx_path(path))
            && (self.include.is_empty() || self.include.is_match(rel))
    }

    pub fn rust_sqlx_path(&self, path: &std::path::Path) -> bool {
        self.rust_sqlx && path.extension().is_some_and(|extension| extension == "rs")
    }
}

pub fn compile(rule_id: &str, opts: &Options) -> Result<CompiledOptions> {
    let embedded = EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
        .with_extra_executor_names(opts.extra_executor_names.as_deref())
        .with_exclude_executor_names(&opts.exclude_executor_names)
        .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
        .with_trusted_sql_tags(&opts.trusted_sql_tags);
    let rust_sqlx = no_mistakes_postgres_engine::profiles::admits_sqlx_rule(rule_id, &embedded);
    Ok(CompiledOptions {
        include: GlobMatcher::new(&opts.include, &format!("{rule_id} include"))?,
        exclude: GlobMatcher::new(&opts.exclude, &format!("{rule_id} exclude"))?,
        embedded,
        rust_sqlx,
        finite_domain_assertions: opts.finite_domain_assertions.clone(),
        identifier_validators: opts.identifier_validators.clone(),
        identifier_sources: opts.identifier_sources.clone(),
    })
}

#[cfg(test)]
mod tests;
