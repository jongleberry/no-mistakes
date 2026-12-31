use super::super::CatalogCheckInputs;
use super::ast::{call, list, migration, string};
use super::bindings::Bindings;
use super::model::Models;
use super::pending::Generated;
use super::selection::File;
pub(super) use super::selection::{select, Files};
use anyhow::{ensure, Context, Result};
use ruff_python_ast::ModModule;
use ruff_text_size::Ranged;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

type Id = (String, String);
struct Node<'a> {
    file: &'a File,
    name: &'a str,
    module: Arc<ModModule>,
    lines: Vec<usize>,
    deps: BTreeSet<Id>,
    bindings: Bindings,
}

fn load<'a>(
    input: &CatalogCheckInputs<'_>,
    name: &'a str,
    file: &'a File,
    user: Option<&str>,
) -> Result<Node<'a>> {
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
    let bindings = Bindings::new(&module, user);
    let mut deps = BTreeSet::new();
    for d in dependencies {
        if let Ok(("swappable_dependency", c)) = call(d, "migrations") {
            let target = bindings.user(super::ast::arg(c, "value", 0)?)?;
            let (app, _) = target
                .split_once('.')
                .context("expected app.model for AUTH_USER_MODEL")?;
            if app != file.label {
                deps.insert((app.into(), "__first__".into()));
            }
            continue;
        }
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
        bindings,
    })
}

pub(super) fn translate(
    input: &CatalogCheckInputs<'_>,
    files: &Files,
    selected: &[String],
    projects: &[String],
) -> Result<Vec<(String, Generated)>> {
    let user = super::bindings::configured_user(input, projects)?;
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
        let node = load(input, name, file, user.as_deref()).with_context(|| name.clone())?;
        ensure!(
            nodes.insert(id, node).is_none(),
            "duplicate migration {name}"
        );
    }
    connect(&mut nodes, &mut children, &mut ready)?;
    let mut models = Models::default();
    let mut output = Vec::new();
    while let Some(id) = ready.pop_first() {
        let node = nodes.remove(&id).context("missing migration node")?;
        models.bindings = node.bindings;
        let mut sql = Generated::default();
        let mut deferred = super::pending::Pending::default();

        for op in migration(&node.module)?.1 {
            let start = node.lines.partition_point(|i| *i < usize::from(op.start())) + 1;
            deferred.line = start;
            let (kind, c) = call(op, "migrations").with_context(|| node.name.to_owned())?;
            let ddl = models
                .apply(&id.0, node.file.key, kind, c, &mut deferred)
                .with_context(|| format!("{}:{start} {kind}", node.name))?;
            sql.push(start, &ddl);
            deferred.end_operation();
        }
        for (line, ddl) in deferred
            .finish(&mut models)
            .with_context(|| node.name.to_owned())?
        {
            sql.push(line, &ddl);
        }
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

// Django resolves a swappable dependency against the target app's first migration.
fn connect(
    nodes: &mut BTreeMap<Id, Node<'_>>,
    children: &mut BTreeMap<Id, Vec<Id>>,
    ready: &mut BTreeSet<Id>,
) -> Result<()> {
    let mut roots: BTreeMap<String, Vec<Id>> = BTreeMap::new();
    for (id, node) in nodes.iter() {
        if !node.deps.iter().any(|parent| parent.0 == id.0) {
            roots.entry(id.0.clone()).or_default().push(id.clone());
        }
    }
    for (id, node) in nodes.iter_mut() {
        let mut deps = BTreeSet::new();
        for parent in &node.deps {
            let resolved = if parent.1 == "__first__" {
                let Some([root]) = roots.get(&parent.0).map(Vec::as_slice) else {
                    anyhow::bail!(
                        "{}: missing or ambiguous initial migration for {}",
                        node.name,
                        parent.0
                    )
                };
                root
            } else {
                parent
            };
            deps.insert(resolved.clone());
            children
                .entry(resolved.clone())
                .or_default()
                .push(id.clone());
        }
        node.deps = deps;
        if node.deps.is_empty() {
            ready.insert(id.clone());
        }
    }
    Ok(())
}
