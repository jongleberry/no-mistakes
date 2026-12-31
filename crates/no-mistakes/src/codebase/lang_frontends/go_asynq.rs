use super::http;
use super::http_clients::code_captures;
use regex::Regex;
use std::sync::OnceLock;

const ASYNQ_IMPORT: &str = "github.com/hibiken/asynq";

pub(super) fn extract(
    text: &str,
    imports: &[String],
    in_code: &dyn Fn(usize) -> bool,
) -> (Vec<String>, Vec<String>) {
    if !imports.iter().any(|import| import == ASYNQ_IMPORT) {
        return (Vec::new(), Vec::new());
    }
    let enqueues = extract_values(text, asynq_task_re(), in_code, false);
    let workers = extract_values(text, asynq_handle_re(), in_code, true);
    (enqueues, workers)
}

fn extract_values(
    source: &str,
    re: &Regex,
    in_code: &dyn Fn(usize) -> bool,
    exclude_http_patterns: bool,
) -> Vec<String> {
    let mut values: Vec<String> = code_captures(source, re, in_code)
        .filter_map(|cap| cap.get(1).or_else(|| cap.get(2)).map(|m| m.as_str()))
        .filter(|value| !exclude_http_patterns || !http::is_http_pattern(value))
        .map(str::to_string)
        .collect();
    values.sort();
    values.dedup();
    values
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
