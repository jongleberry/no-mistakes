use super::SqlRelationsArgs;
use crate::codebase::import_usages::paths::normalize_input_path;
use anyhow::{anyhow, ensure, Result};
use no_mistakes_postgres_engine::template_relations::TemplateRelationOptions;
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, TrustedSqlTag};
use no_mistakes_postgres_sql::sql_names::{decoded_parts, parts};
use std::path::{Path, PathBuf};

/// The validated inputs of one request.
pub struct PreparedSqlRelations {
    pub(super) root: PathBuf,
    pub(super) files: Vec<PathBuf>,
    pub(super) config_error: Option<String>,
    pub(super) target: TemplateRelationOptions,
    /// Requested relations as an optional schema and a name.
    relations: Vec<(Option<String>, String)>,
}

pub(super) const MISSING_SOURCE: &str =
    "at least one of sqlTags, sqlConstants or importSpecifier is required";

impl PreparedSqlRelations {
    pub fn new(args: &SqlRelationsArgs, cwd: &Path) -> Result<Self> {
        Self::with_source_error(args, cwd, MISSING_SOURCE)
    }

    pub(super) fn with_source_error(
        args: &SqlRelationsArgs,
        cwd: &Path,
        missing_source: &str,
    ) -> Result<Self> {
        ensure!(
            !args.files.is_empty(),
            "files must contain at least one path"
        );
        ensure!(
            args.files.iter().all(|file| !file.as_os_str().is_empty()),
            "files must not contain an empty path"
        );
        let executors = build_executors(args)?;
        ensure!(
            !args.sql_tags.is_empty() || !args.sql_constants.is_empty() || executors.is_some(),
            "{missing_source}"
        );
        let tags = args
            .sql_tags
            .iter()
            .map(|tag| trusted(tag))
            .collect::<Result<Vec<_>>>()?;
        let relations = args
            .relations
            .iter()
            .map(|relation| requested(relation))
            .collect::<Result<Vec<_>>>()?;
        // Absolute, so that rows stay root-relative under `--root .` too.
        let root = args.root.as_deref().unwrap_or(cwd);
        let root = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(cwd, root));
        let mut files: Vec<_> = args
            .files
            .iter()
            .map(|file| normalize_input_path(file, &root, cwd))
            .collect();
        files.sort();
        files.dedup();
        let mut constants = std::collections::BTreeMap::<_, std::collections::BTreeSet<_>>::new();
        for selector in &args.sql_constants {
            let invalid = || {
                anyhow!("invalid sql constant `{selector}`: expected FILE#NAME with a TS/JS input file and exported identifier")
            };
            let (module, name) = selector
                .rsplit_once('#')
                .filter(|(module, name)| {
                    !module.trim().is_empty()
                        && !module.contains('\0')
                        && oxc_syntax::identifier::is_identifier_name(name)
                })
                .ok_or_else(invalid)?;
            let path = normalize_input_path(Path::new(module), &root, cwd);
            ensure!(
                crate::codebase::dependencies::extract::is_indexable(&path)
                    && files.binary_search(&path).is_ok(),
                invalid()
            );
            constants.entry(path).or_default().insert(name.to_owned());
        }
        let mut prepared = Self {
            root,
            files,
            config_error: None,
            target: TemplateRelationOptions {
                identifier_helpers: Default::default(),
                tags,
                executors,
                constants: constants.into(),
            },
            relations,
        };
        prepared.add_identifiers(&args.sql_identifier_helpers)?;
        Ok(prepared)
    }

    /// Whether a relation as the SQL spells it was asked for.
    pub(super) fn keeps(&self, schema: Option<&str>, name: &str) -> bool {
        self.relations.is_empty()
            || self.relations.iter().any(|(wanted_schema, wanted_name)| {
                wanted_name == name
                    && wanted_schema
                        .as_deref()
                        .zip(schema)
                        .is_none_or(|(wanted, found)| wanted == found)
            })
    }
}

fn build_executors(args: &SqlRelationsArgs) -> Result<Option<EmbeddedSqlOptions>> {
    let has_executor_options = args.executor_names.is_some()
        || args.extra_executor_names.is_some()
        || args.exclude_executor_names.is_some()
        || args.executor_factory_names.is_some()
        || args.executor_type_names.is_some();
    let Some(specifier) = args.import_specifier.as_deref() else {
        ensure!(
            !has_executor_options,
            "importSpecifier is required when executor options are set"
        );
        return Ok(None);
    };
    ensure!(
        !specifier.trim().is_empty(),
        "importSpecifier must not be empty"
    );
    ensure!(
        !(args.executor_names.is_some() && args.extra_executor_names.is_some()),
        "executorNames and extraExecutorNames cannot both be set; use extraExecutorNames to extend the defaults"
    );
    Ok(Some(
        EmbeddedSqlOptions::configured(
            specifier,
            args.executor_names.as_deref().unwrap_or_default(),
        )
        .with_extra_executor_names(args.extra_executor_names.as_deref())
        .with_exclude_executor_names(args.exclude_executor_names.as_deref().unwrap_or_default())
        .with_scoped_executors(
            args.executor_factory_names.as_deref().unwrap_or_default(),
            args.executor_type_names.as_deref().unwrap_or_default(),
        ),
    ))
}

fn trusted(tag: &str) -> Result<TrustedSqlTag> {
    tag.rsplit_once('#')
        .filter(|(module, name)| !module.is_empty() && !name.is_empty())
        .map(|(module, name)| TrustedSqlTag {
            module: module.to_string(),
            name: name.to_string(),
        })
        .ok_or_else(|| anyhow!("invalid sql tag `{tag}`: expected MODULE#NAME"))
}

/// Read a requested relation as PostgreSQL reads a name in SQL.
fn requested(relation: &str) -> Result<(Option<String>, String)> {
    let invalid = || anyhow!("invalid relation `{relation}`: expected [SCHEMA.]NAME");
    ensure!(
        parts(relation).iter().all(|part| !part.is_empty()),
        invalid()
    );
    let mut names = decoded_parts(relation);
    let name = names.pop().ok_or_else(invalid)?;
    let schema = names.pop();
    ensure!(names.is_empty(), invalid());
    Ok((schema, name))
}
