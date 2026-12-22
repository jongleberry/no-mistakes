fn setup(router: Store, client: Cache) {
    router.route(path, handler);
    client.get(url);
    let local: Store = make_router();
    local.route(path, handler);
    let nested: Store = factory.build();
    nested.nest(path, handler);
    let value: Cache = make_client();
    value.get(url);
    routers.for_each(|r: Store| r.route(path, handler));
}
