use super::super::CatalogCheckInputs;
use super::ast::{call, list, migration, string};
use super::model::Models;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::{postgres_project_pattern, schema::ImplicitPrimaryKey};
use anyhow::{ensure, Context, Result};
use ruff_python_ast::ModModule;
use ruff_text_size::Ranged;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
};

pub(super) struct File {
    pub(super) projects: BTreeSet<String>,
    pub(super) path: PathBuf,
    label: String,
    key: Option<ImplicitPrimaryKey>,
}

pub(super) type Files = BTreeMap<String, File>;

pub(super) fn select(input: &CatalogCheckInputs<'_>) -> Result<Files> {
    let mut builder = globset::GlobSetBuilder::new();
    let mut patterns = Vec::new();
    for (project_name, project) in &input.config.projects {
        let Some(pg) = &project.postgres else {
            continue;
        };
        for (label, app) in &pg.django_migrations {
            for pattern in &app.include {
                let glob = postgres_project_pattern(project.root.as_deref(), pattern);
                builder.add(
                    globset::GlobBuilder::new(&glob)
                        .literal_separator(true)
                        .build()?,
                );
                patterns.push((
                    project_name,
                    label,
                    app.implicit_primary_key,
                    pattern,
                    false,
                ));
            }
        }
    }
    let mut files = Files::new();
    if patterns.is_empty() {
        return Ok(files);
    }
    let globs = builder.build()?;
    let mut matches = Vec::new();
    for path in input.sources.inventory().paths().iter() {
        if !path.extension().is_some_and(|e| e == "py") || path.ends_with("__init__.py") {
            continue;
        }
        let name = relative_slash_path(input.root, path);
        globs.matches_into(&name, &mut matches);
        for &index in &matches {
            let (project, label, key, _, found) = &mut patterns[index];
            *found = true;
            let file = files.entry(name.clone()).or_insert_with(|| File {
                projects: BTreeSet::new(),
                path: path.to_owned(),
                label: label.to_string(),
                key: *key,
            });
            ensure!(
                file.label == **label && file.key == *key,
                "djangoMigrations: {name} assigned to both {} and {label} or conflicting key types",
                file.label
            );
            file.projects.insert(project.to_string());
        }
    }
    for (_, label, _, pattern, found) in patterns {
        ensure!(
            found,
            "djangoMigrations.{label}: {pattern} matched no migration files"
        );
    }
    Ok(files)
}

type Id = (String, String);
struct Node<'a> {
    file: &'a File,
    name: &'a str,
    module: Arc<ModModule>,
    lines: Vec<usize>,
    deps: BTreeSet<Id>,
}

fn load<'a>(input: &CatalogCheckInputs<'_>, name: &'a str, file: &'a File) -> Result<Node<'a>> {
    let path = &file.path;
    let source = input.sources.read_source_path(path)?;
    let module = input
        .sources
        .python_module(path, &source)
        .map_err(|error| {
            input.sources.record_python_error(path, error.clone());
            anyhow::anyhow!("{error}")
        })?;
    let (dependencies, _) = migration(&module)?;
    let mut deps = BTreeSet::new();
    for d in dependencies {
        let [app, id] = list(d).context("swappable or computed dependency")? else {
            anyhow::bail!("invalid dependency")
        };
        deps.insert((string(app)?.to_owned(), string(id)?.to_owned()));
    }
    let lines = source.match_indices('\n').map(|(i, _)| i).collect();
    Ok(Node {
        file,
        name,
        module,
        lines,
        deps,
    })
}

pub(super) fn translate(
    input: &CatalogCheckInputs<'_>,
    files: &Files,
    selected: &[String],
) -> Result<Vec<(String, String)>> {
    let mut nodes = BTreeMap::new();
    let mut children: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    let mut ready = BTreeSet::new();
    for name in selected {
        let file = &files[name];
        let id = (
            file.label.clone(),
            file.path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .context("migration name must be valid UTF-8")?
                .to_owned(),
        );
        let node = load(input, name, file).with_context(|| name.clone())?;
        for parent in &node.deps {
            children.entry(parent.clone()).or_default().push(id.clone());
        }
        if node.deps.is_empty() {
            ready.insert(id.clone());
        }
        ensure!(
            nodes.insert(id, node).is_none(),
            "duplicate migration {name}"
        );
    }
    let mut models = Models::default();
    let mut output = Vec::new();
    while let Some(id) = ready.pop_first() {
        let node = nodes.remove(&id).context("missing migration node")?;
        let mut sql = String::new();
        let mut deferred = super::pending::Pending::default();
        let mut line = 1;
        for op in migration(&node.module)?.1 {
            let start = node.lines.partition_point(|i| *i < usize::from(op.start())) + 1;
            while line < start {
                sql.push('\n');
                line += 1;
            }
            let (kind, c) = call(op, "migrations").with_context(|| node.name.to_owned())?;
            let ddl = models
                .apply(&id.0, node.file.key, kind, c, &mut deferred)
                .with_context(|| format!("{}:{start} {kind}", node.name))?;
            line += ddl.matches('\n').count();
            sql.push_str(&ddl);
            sql.push_str("; ");
        }
        sql.push_str(
            &deferred
                .finish(&mut models)
                .with_context(|| node.name.to_owned())?,
        );
        output.push((node.name.to_owned(), sql));
        for child in children.remove(&id).unwrap_or_default() {
            let next = nodes.get_mut(&child).context("missing dependent")?;
            next.deps.remove(&id);
            if next.deps.is_empty() {
                ready.insert(child);
            }
        }
    }
    if let Some((id, node)) = nodes.first_key_value() {
        anyhow::bail!(
            "{}: cyclic or missing dependency for {id:?}: {:?}",
            node.name,
            node.deps
        )
    }
    Ok(output)
}
