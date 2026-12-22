pub fn mount(router: axum::Router, path: &str) -> axum::Router {
    router.route(path, axum::routing::get(handler))
}

async fn handler() {}
