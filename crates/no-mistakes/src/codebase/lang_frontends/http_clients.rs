use regex::Regex;

#[path = "http_dotnet.rs"]
mod dotnet;
#[path = "http_go.rs"]
mod go;
#[path = "http_client_regex.rs"]
mod regexes;
#[path = "http_rust.rs"]
mod rust;
#[path = "http_rust_match.rs"]
mod rust_match;
pub(crate) use dotnet::extract_dotnet_facts;
pub(crate) use go::extract_go_facts_from_tree;
pub(crate) use rust::extract_rust_facts_from_file;
#[path = "http_route_pattern.rs"]
mod route_pattern;
pub(crate) use route_pattern::normalize_route_pattern;

pub(crate) fn extract_python(source: &str, masked: &str) -> Vec<String> {
    let mut positions = source.char_indices().zip(masked.chars());
    paths_from_matching(source, &[regexes::python()], |start| {
        positions
            .find(|((offset, _), _)| *offset == start)
            .is_some_and(|(_, code)| code != ' ')
    })
}

pub(super) fn go_in_code(source: &str) -> impl Fn(usize) -> bool + '_ {
    let strings: Vec<_> = regexes::go_context_tokens()
        .find_iter(source)
        .filter(|token| token.len() > 1 && token.as_str().starts_with(['"', '\'', '`']))
        .collect();
    move |offset| {
        let following = strings.partition_point(|token| token.start() <= offset);
        following == 0 || strings[following - 1].end() <= offset
    }
}

pub(crate) fn extract_ruby(source: &str) -> Vec<String> {
    paths_from(
        source,
        &[regexes::ruby(), regexes::ruby_bare(), regexes::ruby_net()],
    )
}

pub(crate) fn extract_php(source: &str) -> Vec<String> {
    paths_from(source, &[regexes::php(), regexes::php_request()])
}

pub(crate) fn extract_jvm(source: &str) -> Vec<String> {
    paths_from(source, &[regexes::jvm()])
}

pub(crate) fn extract_elixir(source: &str) -> Vec<String> {
    paths_from(source, &[regexes::elixir()])
}

pub(super) fn code_captures<'a>(
    source: &'a str,
    re: &'a Regex,
    mut in_code: impl FnMut(usize) -> bool + 'a,
) -> impl Iterator<Item = regex::Captures<'a>> + 'a {
    let mut offset = 0;
    std::iter::from_fn(move || loop {
        let capture = re.captures_at(source, offset)?;
        let matched = capture.get(0)?;
        if in_code(matched.start()) {
            offset = matched.end();
            return Some(capture);
        }
        offset = matched.start() + source[matched.start()..].chars().next()?.len_utf8();
    })
}

fn paths_from(source: &str, patterns: &[&Regex]) -> Vec<String> {
    paths_from_matching(source, patterns, |_| true)
}

fn paths_from_matching(
    source: &str,
    patterns: &[&Regex],
    mut in_code: impl FnMut(usize) -> bool,
) -> Vec<String> {
    let mut paths = Vec::new();
    for pattern in patterns {
        paths.extend(
            code_captures(source, pattern, &mut in_code)
                .filter_map(|cap| static_path(first_group(&cap))),
        );
    }
    paths.sort();
    paths.dedup();
    paths
}

fn first_group<'a>(cap: &'a regex::Captures<'a>) -> Option<&'a str> {
    cap.iter()
        .skip(1)
        .flatten()
        .map(|group| group.as_str())
        .next()
}

fn static_path(raw: Option<&str>) -> Option<String> {
    super::http_evidence::static_client_path(raw?, false)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "http_clients_tests.rs"]
mod tests;
