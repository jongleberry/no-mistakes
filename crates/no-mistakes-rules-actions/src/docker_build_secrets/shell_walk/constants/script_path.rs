//! The path of a script named through a variable or a script-relative folder,
//! such as `bash "$here/push.sh"`.

use super::script_dir::{eval_dir_expr, ResolvedDir, ScriptOrigin};
use super::{step_assignment, AssignStep};
use std::collections::BTreeMap;
use tree_sitter::Node;

/// Only the single top-level assignments before the word count, so a value that
/// a branch or a function sets stays unknown.
pub(in super::super) fn script_path(
    root: Node<'_>,
    word: Node<'_>,
    script: &str,
    origin: Option<ScriptOrigin<'_>>,
) -> Option<ResolvedDir> {
    let mut values = BTreeMap::new();
    for node in root.named_children(&mut root.walk()) {
        if node.end_byte() > word.start_byte() {
            break;
        }
        let assignments = if node.kind() == "declaration_command" {
            node.named_children(&mut node.walk()).collect()
        } else {
            vec![node]
        };
        for assignment in assignments {
            if matches!(
                step_assignment(root, assignment, script, &mut values, origin),
                AssignStep::Stop
            ) {
                return None;
            }
        }
    }
    eval_dir_expr(word, script, &values, origin)
}
