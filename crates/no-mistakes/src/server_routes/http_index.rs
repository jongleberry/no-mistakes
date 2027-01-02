use super::ServerRoute;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(crate) struct Target<'a> {
    pub file: PathBuf,
    pub route: &'a ServerRoute,
    shape: String,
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
        let head_shapes: Vec<&'b str> = if method == "HEAD" {
            self.by_method
                .get("HEAD")
                .into_iter()
                .flat_map(move |index| index.matches(path))
                .map(|target| target.shape.as_str())
                .collect()
        } else {
            Vec::new()
        };
        let fallback = (method == "HEAD").then_some(&self.implicit_head);
        self.by_method
            .get(method)
            .into_iter()
            .chain(self.by_method.get("ALL"))
            .chain(
                (method == "unknown")
                    .then(|| self.by_method.values())
                    .into_iter()
                    .flatten(),
            )
            .flat_map(move |index| index.matches(path))
            .chain(
                fallback
                    .into_iter()
                    .flat_map(move |index| index.matches(path))
                    .filter(move |target| {
                        head_shapes.is_empty() || !head_shapes.contains(&target.shape.as_str())
                    }),
            )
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
            let shape = crate::codebase::dependencies::graph::route_shape(&pattern);
            let file = Target { file, route, shape };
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
