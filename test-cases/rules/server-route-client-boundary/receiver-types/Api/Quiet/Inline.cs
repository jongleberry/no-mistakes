class LocalFactory {
    public static Cache Create() => new();
    public Cache Build() => new();
}
class LocalRoutes {
    Cache GetRouter() => new();
    void Register(LocalFactory factory) {
        GetRouter().MapGet(path, handler);
        LocalFactory.Create().MapGet(path, handler);
        factory.Build().MapGet(path, handler);
    }
}
