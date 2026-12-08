fn resolved_backend_pattern(options: &GraphConfigOptions) -> Option<String> {
    if !options.http_route.backend_pattern.is_empty() {
        Some(options.http_route.backend_pattern.clone())
    } else {
        route_backend_pattern(options)
    }
}

fn resolved_backend_register_object(options: &GraphConfigOptions) -> Option<String> {
    if !options.http_route.register_object.is_empty() {
        Some(options.http_route.register_object.clone())
    } else {
        route_backend_register_object(options)
    }
}

fn resolved_backend_prefixes(options: &GraphConfigOptions) -> Vec<String> {
    if !options.http_call.backend_prefixes.is_empty() {
        options.http_call.backend_prefixes.clone()
    } else {
        route_backend_prefixes(options)
    }
}

fn route_backend_prefixes(options: &GraphConfigOptions) -> Vec<String> {
    options.route.backend_prefixes.clone()
}

fn route_backend_pattern(options: &GraphConfigOptions) -> Option<String> {
    (!options.route.backend_pattern.is_empty()).then(|| options.route.backend_pattern.clone())
}

fn route_backend_register_object(options: &GraphConfigOptions) -> Option<String> {
    (!options.route.backend_register_object.is_empty())
        .then(|| options.route.backend_register_object.clone())
}

fn compile_backend_route_seed_globset(
    options: &GraphConfigOptions,
    plan_http: bool,
    plan_routes: bool,
) -> Option<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    let mut any = false;
    if plan_http && !resolved_backend_prefixes(options).is_empty() {
        if let (Some(pattern), Some(_)) = (
            resolved_backend_pattern(options),
            resolved_backend_register_object(options),
        ) {
            any |= add_backend_seed_glob(&mut builder, &pattern);
        }
    }
    if plan_routes {
        if let (Some(pattern), Some(_)) = (
            route_backend_pattern(options),
            route_backend_register_object(options),
        ) {
            any |= add_backend_seed_glob(&mut builder, &pattern);
        }
    }
    any.then(|| builder.build().ok()).flatten()
}

fn add_backend_seed_glob(builder: &mut GlobSetBuilder, pattern: &str) -> bool {
    let Ok(glob) = GlobBuilder::new(pattern).literal_separator(false).build() else {
        return false;
    };
    builder.add(glob);
    true
}
