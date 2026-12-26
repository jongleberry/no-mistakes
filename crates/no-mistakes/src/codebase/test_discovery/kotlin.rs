//! Resolve selected Kotlin targets once per owning Gradle build.
use super::TestExecutionTarget;
use crate::codebase::ts_source::SourceStore;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use tree_sitter::{Node, Parser};

#[derive(Default)]
pub struct KotlinTasks(BTreeMap<PathBuf, Result<Vec<String>, String>>);

impl KotlinTasks {
    pub fn resolve(
        &mut self,
        root: &Path,
        sources: &SourceStore,
        file: &str,
        target: &mut TestExecutionTarget,
    ) -> Option<String> {
        let package = target
            .config
            .as_deref()
            .unwrap_or(".")
            .trim_start_matches("./");
        let package = if package == "." { "" } else { package };
        let set = Path::new(file)
            .strip_prefix(package)
            .ok()?
            .strip_prefix("src")
            .ok()?
            .iter()
            .next()?
            .to_str()?;
        if set == "test" {
            return None;
        }
        let build = no_mistakes_invocation::RepoPath::resolve_os_path(root, package)
            .join("build.gradle.kts");
        let names = self.0.entry(build.clone()).or_insert_with(|| {
            let source = sources
                .read_source_path(&build)
                .map_err(|error| error.to_string())?;
            targets(&source).ok_or_else(|| "unrecognized Kotlin build or dynamic target".to_owned())
        });
        let reason = match names {
            Ok(names) => {
                if let Some(task) = task_for(names, set) {
                    *target.base_command.last_mut()? = task;
                    return None;
                }
                "no unique matching declaration"
            }
            Err(reason) => reason.as_str(),
        };
        let path = no_mistakes_invocation::RepoPath::relative_os_display(root, &build);
        Some(format!("Cannot determine a unique JVM test task for {set} from {path} ({reason}). Keeping Gradle task `test`. Check the Kotlin target and source set."))
    }
}

fn task_for(names: &[String], set: &str) -> Option<String> {
    let mut tasks = names
        .iter()
        .map(|name| format!("{name}Test"))
        .filter(|task| set == "commonTest" || task == set);
    let task = tasks.next()?;
    tasks.next().is_none().then_some(task)
}

fn targets(source: &str) -> Option<Vec<String>> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_kotlin_ng::LANGUAGE.into())
        .ok()?;
    let tree = parser.parse(source, None)?;
    let root = tree.root_node();
    if root.has_error() {
        return None;
    }
    let mut names = Vec::new();
    for block in root.named_children(&mut root.walk()) {
        if !call(block, "kotlin", source) {
            continue;
        }
        let lambda = block.named_child(1)?;
        if lambda.kind() != "annotated_lambda" {
            continue;
        }
        let body = lambda.named_child(0)?;
        for statement in body.named_children(&mut body.walk()) {
            // A trailing configuration lambda wraps the call in a second call.
            let inner = statement.named_child(0);
            let invocation = inner
                .filter(|n| call(*n, "jvm", source))
                .unwrap_or(statement);
            if call(invocation, "jvm", source) {
                names.push(target_name(invocation.named_child(1)?, source)?);
            }
        }
    }
    Some(names)
}

fn call(node: Node<'_>, name: &str, source: &str) -> bool {
    node.kind() == "call_expression"
        && node
            .named_child(0)
            .is_some_and(|id| id.kind() == "identifier" && &source[id.byte_range()] == name)
}

fn target_name(args: Node<'_>, source: &str) -> Option<String> {
    if args.kind() == "annotated_lambda" || args.named_child_count() == 0 {
        return Some("jvm".into());
    }
    let arg = args.named_child(0)?;
    let literal = arg.named_child(0)?;
    if args.named_child_count() != 1 || literal.kind() != "string_literal" {
        return None;
    }
    let name = source[literal.byte_range()]
        .strip_prefix('"')?
        .strip_suffix('"')?;
    (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .then(|| name.to_owned())
}
