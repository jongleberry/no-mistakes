use crate::v2::schema::GoConfig;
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

/// The `use` modules and local `replace` targets in a `go.work` file.
#[doc(hidden)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoWorkFile {
    pub uses: BTreeSet<RepoPath>,
    pub local_replaces: Vec<String>,
    pub has_unreadable_replace: bool,
}

/// The modules below the root that a `go.work` lists.
#[doc(hidden)]
pub fn go_work_modules(text: &str) -> Result<BTreeSet<RepoPath>> {
    go_work_file(text).map(|file| file.uses)
}

/// Parses a `go.work` file once for both `use` modules and local `replace` targets.
#[doc(hidden)]
pub fn go_work_file(text: &str) -> Result<GoWorkFile> {
    let (raw_uses, local_replaces, has_unreadable_replace) = parse_go_work(text)?;
    let uses = raw_uses
        .iter()
        .filter_map(|raw| RepoPath::parse(raw).ok())
        .collect();
    Ok(GoWorkFile {
        uses,
        local_replaces,
        has_unreadable_replace,
    })
}

fn use_paths(text: &str) -> Result<Vec<String>> {
    parse_go_work(text).map(|(uses, _, _)| uses)
}

fn parse_go_work(text: &str) -> Result<(Vec<String>, Vec<String>, bool)> {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&konomanoasa_tree_sitter_gowork::LANGUAGE.into())?;
    let tree = parser.parse(text, None).context("parsing go.work")?;
    let node = tree.root_node();
    ensure!(!node.has_error(), "invalid go.work");
    let mut uses = Vec::new();
    let mut local_replaces = Vec::new();
    let mut has_unreadable_replace = false;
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
            let path = decode_go_path(raw).context("invalid go.work use path")?;
            ensure!(!path.is_empty(), "empty go.work use path");
            uses.push(path);
        } else if node.kind() == "replace_spec" {
            ensure!(
                node.child_by_field_name("issue").is_none(),
                "invalid go.work at line {}",
                node.start_position().row + 1
            );
            let skip_id = node
                .child_by_field_name("new_path")
                .filter(|_| node.child_by_field_name("new_version").is_none())
                .map(|new_path| {
                    let raw = new_path.utf8_text(text.as_bytes())?;
                    match decode_go_path(raw) {
                        Some(target) if is_local_replace_path(&target) => {
                            local_replaces.push(target);
                        }
                        Some(_) => {}
                        None => has_unreadable_replace = true,
                    }
                    Ok::<_, anyhow::Error>(new_path.id())
                })
                .transpose()?;
            if node.child_by_field_name("new_version").is_none() && skip_id.is_none() {
                has_unreadable_replace = true;
            }
            for child in node.named_children(&mut node.walk()) {
                if Some(child.id()) != skip_id {
                    stack.push(child);
                }
            }
            continue;
        }
        stack.extend(node.named_children(&mut node.walk()));
    }
    Ok((uses, local_replaces, has_unreadable_replace))
}

#[path = "workspace_path.rs"]
mod path;
use path::{decode_go_path, is_local_replace_path};

#[cfg(test)]
#[path = "workspace_tests.rs"]
mod tests;
