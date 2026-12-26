use regex::Regex;
use std::sync::OnceLock;

#[path = "php_http_resource_expand.rs"]
mod expand;
#[path = "php_http_resource_scan.rs"]
mod scan;

use expand::quoted;

pub(super) fn extract_filtered_resources(source: &str) -> Vec<(String, String)> {
    let mut routes = Vec::new();
    for caps in resource_call_re().captures_iter(source) {
        let Some(kind) = caps.get(1).map(|item| item.as_str()) else {
            continue;
        };
        let Some(args_at) = caps.get(0).map(|item| item.end()) else {
            continue;
        };
        routes.extend(expand_call(source, kind, args_at).into_iter().flatten());
    }
    routes
}

fn expand_call(source: &str, kind: &str, args_at: usize) -> Option<Vec<(String, String)>> {
    let close = scan::matching_paren(source, args_at)?;
    let args = scan::split_args(&source[args_at..close])?;
    let tail = scan::statement_tail(source, close + 1);
    if kind == "apiResources" {
        return expand_api_resources(&args, tail);
    }
    let call = positional_or_named(&args, kind == "apiResource")?;
    if !expand::static_path(&call.path) || (call.path.contains('.') && has_shallow(tail)) {
        return None;
    }
    let filters = expand::filters(&call.options, tail)?;
    if !call.named
        && expand::bare_form(
            &call.path,
            filters.only.as_deref(),
            filters.except.as_deref(),
        )
    {
        return None;
    }
    let actions = expand::selected(call.api, filters.only.as_deref(), filters.except.as_deref())?;
    Some(expand::expand_actions(&call.path, &call.handler, &actions))
}

struct Call {
    api: bool,
    named: bool,
    path: String,
    handler: String,
    options: String,
}

fn positional_or_named(args: &[&str], api: bool) -> Option<Call> {
    if args
        .iter()
        .filter_map(|arg| arg.trim().split_once(':'))
        .any(|(key, _)| matches!(key.trim(), "name" | "controller"))
    {
        if named_value(args, "options").is_some_and(|value| !literal_options(value)) {
            return None;
        }
        return Some(Call {
            api,
            named: true,
            path: named_value(args, "name").and_then(quoted)?,
            handler: named_value(args, "controller").and_then(class_name)?,
            options: options_arg(args),
        });
    }
    Some(Call {
        api,
        named: false,
        path: quoted(args.first()?)?,
        handler: class_name(args.get(1)?)?,
        options: args.get(2).copied().unwrap_or("").to_string(),
    })
}

fn literal_options(value: &str) -> bool {
    const PREFIX: &str = "<?php ";
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_php::LANGUAGE_PHP.into())
        .expect("compatible PHP grammar");
    let statement = format!("{PREFIX}{value};");
    let Some(tree) = parser.parse(statement, None) else {
        return false;
    };
    let root = tree.root_node();
    !root.has_error()
        && root
            .named_child(1)
            .and_then(|statement| statement.named_child(0))
            .is_some_and(|expression| {
                expression.kind() == "array_creation_expression"
                    && expression.byte_range() == (PREFIX.len()..PREFIX.len() + value.len())
            })
}

fn options_arg(args: &[&str]) -> String {
    args.iter()
        .copied()
        .filter(|arg| {
            arg.trim_start().starts_with('[')
                || arg
                    .trim()
                    .split_once(':')
                    .is_some_and(|(key, _)| matches!(key.trim(), "options" | "only" | "except"))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn expand_api_resources(args: &[&str], tail: &str) -> Option<Vec<(String, String)>> {
    if args.len() != 1 || tail.contains("->only") || tail.contains("->except") || has_shallow(tail)
    {
        return None;
    }
    let body = args[0].trim().strip_prefix('[')?.strip_suffix(']')?;
    let mut routes = Vec::new();
    for entry in scan::split_args(body)? {
        let (key, value) = entry.split_once("=>")?;
        let path = quoted(key)?;
        if !expand::static_path(&path) {
            return None;
        }
        let handler = class_name(value)?;
        routes.extend(expand::expand_actions(&path, &handler, expand::API_ACTIONS));
    }
    (!routes.is_empty()).then_some(routes)
}

fn has_shallow(tail: &str) -> bool {
    tail.split("->").skip(1).any(|member| {
        member
            .trim_start()
            .strip_prefix("shallow")
            .is_some_and(|rest| rest.trim_start().starts_with('('))
    })
}

fn named_value<'a>(args: &'a [&'a str], key: &str) -> Option<&'a str> {
    args.iter().find_map(|arg| {
        let (name, value) = arg.trim().split_once(':')?;
        (name.trim() == key).then_some(value.trim())
    })
}

fn class_name(text: &str) -> Option<String> {
    let class = text
        .trim()
        .trim_end_matches(',')
        .strip_suffix("::class")?
        .trim();
    if class.is_empty()
        || !class
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '\\')
    {
        return None;
    }
    Some(class.replace('\\', ".").trim_start_matches('.').to_string())
}

fn resource_call_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"Route::(apiResources|apiResource|resource)\s*\(").expect("resource call")
    })
}
