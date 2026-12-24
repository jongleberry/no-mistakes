use crate::config::v2::schema::GoConfig;
use anyhow::{bail, ensure, Context, Result};
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeSet;
use std::path::Path;

/// Read the root's `go.work`, which decides where Go finds a module whether or
/// not `workspace` asks for its modules. Only `workspace` needs a valid file.
pub(super) fn expand(
    root: &Path,
    go: &mut GoConfig,
    read: impl Fn(&Path) -> Result<String>,
) -> Result<()> {
    let paths = read(&RepoPath::resolve_os_path(root, "go.work"))
        .context("reading go.work")
        .and_then(|text| use_paths(&text));
    let paths = match paths {
        Err(_) if !go.workspace => return Ok(()),
        paths => paths?,
    };
    let mut listed = BTreeSet::new();
    for raw in paths {
        let module = match RepoPath::parse(&raw) {
            Ok(module) => module,
            Err(_) if !go.workspace => continue,
            Err(_) => bail!("go.work use path outside root: {raw}"),
        };
        let name = module.display_or_dot().to_owned();
        if go.workspace && !go.modules.contains(&name) {
            go.modules.push(name);
        }
        listed.insert(module);
    }
    go.go_work = Some(listed);
    Ok(())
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
