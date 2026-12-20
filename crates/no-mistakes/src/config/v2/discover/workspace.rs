use crate::config::v2::schema::GoConfig;
use anyhow::{ensure, Context, Result};
use no_mistakes_invocation::RepoPath;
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
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&konomanoasa_tree_sitter_gowork::LANGUAGE.into())?;
    let tree = parser.parse(&text, None).context("parsing go.work")?;
    let node = tree.root_node();
    ensure!(!node.has_error(), "invalid go.work");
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
            let module = RepoPath::parse(path)
                .map_err(|_| anyhow::anyhow!("go.work use path outside root: {raw}"))?
                .display_or_dot()
                .to_owned();
            if !go.modules.contains(&module) {
                go.modules.push(module);
            }
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    Ok(())
}
