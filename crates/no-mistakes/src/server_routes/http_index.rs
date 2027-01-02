use super::ServerRoute;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(crate) struct Target<'a> {
    pub file: PathBuf,
    pub route: &'a ServerRoute,
}

/// Both the dependency graph and server reports project this same method/path join.
#[derive(Default)]
pub(crate) struct HttpIndex<'a> {
    by_method: HashMap<String, Routes<'a>>,
    implicit_head: Routes<'a>,
}

impl<'a> HttpIndex<'a> {
    pub fn new(root: &Path, routes: &'a [ServerRoute]) -> Self {
        let mut index = Self::default();
        for route in routes {
            index
                .by_method
                .entry(route.method.to_ascii_uppercase())
                .or_default()
                .insert(root, route);
            if route.method.eq_ignore_ascii_case("GET") && route.serves_head_for_get() {
                index.implicit_head.insert(root, route);
            }
        }
        index
    }
    pub fn targets<'b>(
        &'b self,
        method: &str,
        path: &'b str,
    ) -> impl Iterator<Item = &'b Target<'a>> {
        let path = path.split(['?', '#']).next().unwrap_or(path);
        let path = if path == "/" {
            path
        } else {
            path.strip_suffix('/').unwrap_or(path)
        };
        let explicit_head = method == "HEAD"
            && self
                .by_method
                .get("HEAD")
                .is_some_and(|index| index.matches(path).next().is_some());
        let fallback = (method == "HEAD" && !explicit_head).then_some(&self.implicit_head);
        self.by_method
            .get(method)
            .into_iter()
            .chain(self.by_method.get("ALL"))
            .chain(fallback)
            .chain(
                (method == "unknown")
                    .then(|| self.by_method.values())
                    .into_iter()
                    .flatten(),
            )
            .flat_map(move |index| index.matches(path))
    }
}

#[derive(Default)]
struct Routes<'a> {
    exact: HashMap<String, Vec<Target<'a>>>,
    patterns: Vec<(String, Target<'a>)>,
}

impl<'a> Routes<'a> {
    fn insert(&mut self, root: &Path, route: &'a ServerRoute) {
        for path in route.matching_sources() {
            let pattern = crate::server_routes::normalize::normalize_route_for_matching(path);
            let file = no_mistakes_invocation::RepoPath::resolve_os_path(root, &route.file);
            let file = Target { file, route };
            if route.is_project_http_pattern(&pattern) {
                self.patterns.push((pattern, file));
            } else {
                self.exact.entry(pattern).or_default().push(file);
            }
        }
    }

    fn matches<'b>(&'b self, path: &'b str) -> impl Iterator<Item = &'b Target<'a>> + 'b {
        let exact = self.exact.get(path).into_iter().flatten();
        let patterns = self.patterns.iter().filter_map(|(pattern, file)| {
            crate::codebase::ts_routes::matcher::matches(path, pattern).then_some(file)
        });
        exact.chain(patterns)
    }
}
