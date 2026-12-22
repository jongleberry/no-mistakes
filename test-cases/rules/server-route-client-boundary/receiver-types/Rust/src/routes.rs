fn setup(router: axum::Router, client: reqwest::Client) {
    router.route(path, handler);
    client.get(url);
    make_router().route(path, handler);
    factory.build().nest(path, handler);
    make_client().get(url);
    routers.for_each(|r| r.route(path, handler));
}
