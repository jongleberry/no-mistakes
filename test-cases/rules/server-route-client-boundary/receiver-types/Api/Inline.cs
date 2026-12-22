class Routes {
    void Register(RouterFactory factory) {
        GetRouter().MapGet(path, handler);
        RouterFactory.Create().MapGet(path, handler);
        factory.Build().MapGet(path, handler);
    }
}
