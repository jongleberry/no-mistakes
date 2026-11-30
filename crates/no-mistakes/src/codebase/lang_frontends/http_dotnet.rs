use super::{paths_from, regexes, static_path};
use regex::Regex;
use std::sync::OnceLock;

pub(crate) fn extract_dotnet(source: &str) -> Vec<String> {
    let mut paths = paths_from(source, &[regexes::dotnet_message()]);
    paths.extend(dotnet_method().find_iter(source).filter_map(|method| {
        let tail = source[method.end()..].trim_start();
        let args = if tail.starts_with('<') {
            after_type_arguments(tail)?.trim_start()
        } else {
            tail
        };
        let capture = literal_argument().captures(args)?;
        static_path(capture.get(1).map(|value| value.as_str()))
    }));
    paths.sort();
    paths.dedup();
    paths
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
    RE.get_or_init(|| Regex::new(r#"^\(\s*"([^"]+)"\s*[,)]"#).expect("dotnet client argument"))
}
