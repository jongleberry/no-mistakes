#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
struct RouteDef {
    file: PathBuf,
    pattern: String,
    method: String,
    implicit_head: bool,
    is_page: bool,
}

impl RouteDef {
    fn page(file: PathBuf, pattern: String) -> Self {
        Self {
            file,
            pattern,
            method: "GET".into(),
            implicit_head: true,
            is_page: true,
        }
    }

    fn wildcard(file: PathBuf, pattern: String) -> Self {
        Self {
            file,
            pattern,
            method: "*".to_string(),
            implicit_head: false,
            is_page: false,
        }
    }
}

struct RouteDefMeta<'a> {
    method: &'a str,
    implicit_head: bool,
    is_page: bool,
}

fn expand_rewrites_typed(
    rewrites: &[crate::config::v2::schema::RewriteRule],
    real_routes: &[RouteDef],
) -> Vec<RouteDef> {
    if rewrites.is_empty() {
        return Vec::new();
    }
    let tuples: Vec<(PathBuf, String)> = real_routes
        .iter()
        .map(|route| (route.file.clone(), route.pattern.clone()))
        .collect();
    let by_key: HashMap<(PathBuf, String), Vec<RouteDefMeta<'_>>> =
        real_routes.iter().fold(HashMap::new(), |mut acc, route| {
            acc.entry((route.file.clone(), route.pattern.clone()))
                .or_default()
                .push(RouteDefMeta {
                    method: route.method.as_str(),
                    implicit_head: route.implicit_head,
                    is_page: route.is_page,
                });
            acc
        });
    let expanded = crate::routes::rewrites::expand_rewrites_with_sources(rewrites, &tuples);
    let mut out = Vec::new();
    for (file, pattern, source_pattern) in expanded {
        if let Some(methods) = by_key.get(&(file.clone(), source_pattern)) {
            for meta in methods {
                out.push(RouteDef {
                    file: file.clone(),
                    pattern: pattern.clone(),
                    method: meta.method.to_string(),
                    implicit_head: meta.implicit_head,
                    is_page: meta.is_page,
                });
            }
        } else {
            out.push(RouteDef::wildcard(file, pattern));
        }
    }
    out
}
