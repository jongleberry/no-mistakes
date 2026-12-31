use super::http;
use super::http_clients::code_captures;
use regex::Regex;
use std::sync::OnceLock;

const ASYNQ_IMPORT: &str = "github.com/hibiken/asynq";
const NET_HTTP_IMPORT: &str = "net/http";

pub(super) fn extract(
    text: &str,
    imports: &[String],
    in_code: &dyn Fn(usize) -> bool,
) -> (Vec<String>, Vec<String>) {
    let has_asynq = imports.iter().any(|import| import == ASYNQ_IMPORT);
    let has_net_http = imports.iter().any(|import| import == NET_HTTP_IMPORT);
    let enqueues = if has_asynq {
        extract_values(text, asynq_task_re(), in_code, |_| false)
    } else {
        Vec::new()
    };
    let workers = extract_values(text, asynq_handle_re(), in_code, |value| {
        is_http_route_pattern(value, has_net_http, has_asynq)
    });
    (enqueues, workers)
}

fn extract_values(
    source: &str,
    re: &Regex,
    in_code: &dyn Fn(usize) -> bool,
    exclude: impl Fn(&str) -> bool,
) -> Vec<String> {
    let mut values: Vec<String> = code_captures(source, re, in_code)
        .filter_map(|cap| cap.get(1).or_else(|| cap.get(2)).map(|m| m.as_str()))
        .filter(|value| !exclude(value))
        .map(str::to_string)
        .collect();
    values.sort();
    values.dedup();
    values
}

fn is_http_route_pattern(value: &str, has_net_http: bool, has_asynq: bool) -> bool {
    if http::is_http_pattern(value) {
        return true;
    }
    let trimmed = value.trim();
    if let Some((verb, rest)) = trimmed.split_once(char::is_whitespace) {
        if matches!(
            verb,
            "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS" | "CONNECT" | "TRACE"
        ) && rest.trim().contains('/')
        {
            return true;
        }
    }
    has_net_http
        && !has_asynq
        && !trimmed.contains(char::is_whitespace)
        && trimmed
            .split_once('/')
            .is_some_and(|(host, _)| !host.is_empty())
}

fn asynq_task_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"asynq\.NewTask\(\s*(?:"([^"]+)"|`([^`\r\n]+)`)"#).expect("task")
    })
}

fn asynq_handle_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#"HandleFunc\(\s*(?:"([^"]+)"|`([^`\r\n]+)`)"#).expect("handle"))
}
