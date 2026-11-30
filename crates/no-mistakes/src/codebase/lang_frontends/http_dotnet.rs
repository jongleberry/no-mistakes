use super::{code_captures, regexes, static_path};
use crate::codebase::rules::csharp_code_mask;
use regex::Regex;
use std::sync::OnceLock;

pub(crate) fn extract_dotnet(source: &str) -> Vec<String> {
    let code = csharp_code_mask(source);
    let mut paths: Vec<_> = code_captures(source, regexes::dotnet_message(), |start| {
        code.as_bytes()[start] == source.as_bytes()[start]
    })
    .filter_map(|capture| {
        let (_, [path]) = capture.extract();
        dotnet_path(path)
    })
    .collect();
    paths.extend(dotnet_method().find_iter(&code).filter_map(|method| {
        let tail = source[method.end()..].trim_start();
        let args = if tail.starts_with('<') {
            after_type_arguments(tail)?.trim_start()
        } else {
            tail
        };
        let capture = literal_argument().captures(args)?;
        let (_, [path]) = capture.extract();
        dotnet_path(path)
    }));
    paths.sort();
    paths.dedup();
    paths
}

fn dotnet_path(raw: &str) -> Option<String> {
    let path = raw.split_once('?').map_or(raw, |(path, _)| path);
    if path.contains('\\') {
        return None;
    }
    static_path(Some(raw))
}

fn after_type_arguments(tail: &str) -> Option<&str> {
    let mut depth = 0;
    for token in type_punctuation().find_iter(tail) {
        match token.as_str() {
            "<" => depth += 1,
            ">" => {
                depth -= 1;
                if depth == 0 {
                    return Some(&tail[token.end()..]);
                }
            }
            _ => return None,
        }
    }
    None
}

fn type_punctuation() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"[^\w\s.,?\[\]():]").expect("C# type punctuation"))
}

fn dotnet_method() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\.(?:GetAsync|PostAsync|PutAsync|PatchAsync|DeleteAsync|GetFromJsonAsync|PostAsJsonAsync|PutAsJsonAsync|PatchAsJsonAsync)\b")
            .expect("dotnet client method")
    })
}

fn literal_argument() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"^\(\s*"((?:[^"\\\r\n]|\\[^\r\n])+)"\s*[,)]"#).expect("dotnet client argument")
    })
}
