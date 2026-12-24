use crate::config::v2::schema::GoConfig;
use anyhow::{ensure, Context, Result};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn expand(
    root: &Path,
    go: &mut GoConfig,
    read: impl Fn(&Path) -> Result<String>,
) -> Result<()> {
    if !go.workspace {
        return Ok(());
    }
    let text = read(&RepoPath::resolve_os_path(root, "go.work")).context("reading go.work")?;
    for raw in use_paths(&text)? {
        let module = RepoPath::parse(&raw)
            .map_err(|_| anyhow::anyhow!("go.work use path outside root: {raw}"))?
            .display_or_dot()
            .to_owned();
        if !go.modules.contains(&module) {
            go.modules.push(module);
        }
    }
    Ok(())
}

/// The modules that Go finds from `root` through its `go.work`, whether or not
/// the config asks for them. Go cannot use an invalid file either.
pub(crate) fn go_work_modules(root: &Path) -> BTreeSet<RepoPath> {
    std::fs::read_to_string(RepoPath::resolve_os_path(root, "go.work"))
        .ok()
        .and_then(|text| use_paths(&text).ok())
        .into_iter()
        .flatten()
        .filter_map(|raw| RepoPath::parse(&raw).ok())
        .collect()
}

fn use_paths(text: &str) -> Result<Vec<String>> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&konomanoasa_tree_sitter_gowork::LANGUAGE.into())?;
    let tree = parser.parse(text, None).context("parsing go.work")?;
    let node = tree.root_node();
    ensure!(!node.has_error(), "invalid go.work");
    let mut paths = Vec::new();
    let mut stack = vec![node];
    while let Some(node) = stack.pop() {
        ensure!(
            node.kind() != "syntax_issue",
            "invalid go.work at line {}",
            node.start_position().row + 1
        );
        if node.kind() == "use_spec" {
            let raw = node
                .child_by_field_name("path")
                .context("missing go.work use path")?
                .utf8_text(text.as_bytes())?;
            let path = raw.trim_matches(['"', '`']);
            ensure!(!path.is_empty(), "empty go.work use path");
            paths.push(path.to_owned());
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    Ok(paths)
}
