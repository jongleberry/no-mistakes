class Routes : BaseRoutes {
    void Register(WebApplication app) {
        app.MapGet("/", List);
        App.MapGet("/items", List);
    }
}
