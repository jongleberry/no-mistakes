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
    let by_key: HashMap<(PathBuf, String), Vec<(&str, bool, bool)>> =
        real_routes.iter().fold(HashMap::new(), |mut acc, route| {
            acc.entry((route.file.clone(), route.pattern.clone()))
                .or_default()
                .push((route.method.as_str(), route.implicit_head, route.is_page));
            acc
        });
    let expanded = crate::routes::rewrites::expand_rewrites_with_sources(rewrites, &tuples);
    let mut out = Vec::new();
    for (file, pattern, source_pattern) in expanded {
        if let Some(methods) = by_key.get(&(file.clone(), source_pattern)) {
            for (method, implicit_head, is_page) in methods {
                out.push(RouteDef {
                    file: file.clone(),
                    pattern: pattern.clone(),
                    method: (*method).to_string(),
                    implicit_head: *implicit_head,
                    is_page: *is_page,
                });
            }
        } else {
            out.push(RouteDef::wildcard(file, pattern));
        }
    }
    out
}
