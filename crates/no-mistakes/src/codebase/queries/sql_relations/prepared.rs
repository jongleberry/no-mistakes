use super::SqlRelationsArgs;
use crate::codebase::import_usages::paths::normalize_input_path;
use anyhow::{anyhow, ensure, Result};
use no_mistakes_postgres_engine::TrustedSqlTag;
use no_mistakes_postgres_sql::sql_names::{decoded_parts, parts};
use std::path::{Path, PathBuf};

/// The validated inputs of one request.
pub struct PreparedSqlRelations {
    pub(super) root: PathBuf,
    pub(super) files: Vec<PathBuf>,
    pub(super) tags: Vec<TrustedSqlTag>,
    /// Requested relations as an optional schema and a name.
    relations: Vec<(Option<String>, String)>,
}

impl PreparedSqlRelations {
    pub fn new(args: &SqlRelationsArgs, cwd: &Path) -> Result<Self> {
        ensure!(
            !args.files.is_empty(),
            "files must contain at least one path"
        );
        ensure!(
            args.files.iter().all(|file| !file.as_os_str().is_empty()),
            "files must not contain an empty path"
        );
        ensure!(
            !args.sql_tags.is_empty(),
            "sqlTags must contain at least one tag"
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
        Ok(Self {
            root,
            files,
            tags,
            relations,
        })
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
