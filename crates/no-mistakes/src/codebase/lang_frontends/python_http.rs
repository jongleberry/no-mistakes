use regex::Regex;
use std::sync::OnceLock;

pub(super) fn extract_http_routes(source: &str) -> Vec<(String, String)> {
    let source = super::super::strip::mask_triple_quoted_strings(source);
    let mut routes = extract_django_routes(&source);
    routes.sort();
    routes.dedup();
    routes
}

fn extract_django_routes(source: &str) -> Vec<(String, String)> {
    django_route_re()
        .captures_iter(source)
        .filter_map(|cap| {
            Some((
                cap.get(1)?.as_str().to_string(),
                cap.get(2).or_else(|| cap.get(3))?.as_str().to_string(),
            ))
        })
        .collect()
}

fn django_route_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"\b(?:path|re_path)\(\s*["']([^"']*)["']\s*,\s*(?:include\(\s*["']([^"']+)["']|([A-Za-z_][\w.]*))"#,
        )
        .expect("django")
    })
}

// Decorators define their handler in this file. Only Django URL tables
// need cross-file name lookup. Keep both kinds visible to HTTP callers.
pub(super) fn local_routes(
    django: &[(String, String)],
    scope: Option<&mut super::Names>,
) -> Vec<super::super::http_evidence::NativeRouteFact> {
    let Some(scope) = scope.filter(|s| !s.routes.is_empty()) else {
        return Vec::new();
    };
    with_django(django, std::mem::take(&mut scope.routes))
}

pub(super) fn with_django(
    django: &[(String, String)],
    mut routes: Vec<super::super::http_evidence::NativeRouteFact>,
) -> Vec<super::super::http_evidence::NativeRouteFact> {
    routes.extend(django.iter().cloned().map(|(path, handler)| {
        super::super::http_evidence::NativeRouteFact {
            path,
            handler,
            method: "*".into(),
            ..Default::default()
        }
    }));
    routes.sort();
    routes.dedup();
    routes
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "python_http_tests.rs"]
mod tests;
