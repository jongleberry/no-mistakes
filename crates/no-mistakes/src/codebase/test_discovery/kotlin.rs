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
        // Match project discovery's coordinate system without rewriting Gradle's -p argument.
        let resolve = |raw: &str| {
            crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
                root,
                Path::new(raw),
            ))
        };
        let package = resolve(target.config.as_deref().unwrap_or("."));
        let file = resolve(file);
        let set = file
            .strip_prefix(&package)
            .ok()?
            .strip_prefix("src")
            .ok()?
            .iter()
            .next()?
            .to_str()?;
        if set == "test" {
            return None;
        }
        let build = package.join("build.gradle.kts");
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
            if let Some(args) = jvm_arguments(statement, source) {
                names.push(target_name(args, source)?);
            }
        }
    }
    // A conditional, nested or otherwise unclassified JVM call could add a
    // target. A partial list cannot establish unique commonTest ownership.
    (names.len() == jvm_call_count(root, source)).then_some(names)
}

fn call(node: Node<'_>, name: &str, source: &str) -> bool {
    let Some(callee) = callee(node) else {
        return false;
    };
    let direct = callee.kind() == "identifier"
        || callee
            .named_child(0)
            .is_some_and(|receiver| receiver.kind() == "this_expression");
    direct && callee_name(callee, source) == name
}

fn callee(node: Node<'_>) -> Option<Node<'_>> {
    if node.kind() != "call_expression" {
        return None;
    }
    node.named_child(0)
        .filter(|n| matches!(n.kind(), "identifier" | "navigation_expression"))
}

fn callee_name<'a>(callee: Node<'_>, source: &'a str) -> &'a str {
    let name = callee
        .named_children(&mut callee.walk())
        .last()
        .unwrap_or(callee);
    source[name.byte_range()].trim_matches('`')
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

// A property initializer can bind the result of the target declaration.
// A trailing configuration lambda wraps the call in a second call.
fn jvm_arguments<'a>(statement: Node<'a>, source: &str) -> Option<Node<'a>> {
    let value = if statement.kind() == "property_declaration" {
        statement
            .named_children(&mut statement.walk())
            .find(|n| n.kind() == "call_expression")?
    } else {
        statement
    };
    if value.kind() != "call_expression" {
        return None;
    }
    let inner = value.named_child(0)?;
    let invocation = if call(inner, "jvm", source) {
        inner
    } else {
        value
    };
    if call(invocation, "jvm", source) {
        invocation.named_child(1)
    } else {
        None
    }
}

fn jvm_call_count(root: Node<'_>, source: &str) -> usize {
    let mut pending = vec![root];
    let mut count = 0;
    while let Some(node) = pending.pop() {
        if callee(node).is_some_and(|name| callee_name(name, source) == "jvm") {
            count += 1;
        }
        pending.extend(node.named_children(&mut node.walk()));
    }
    count
}
