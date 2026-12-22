class Routes {
    WebApplication app { get; }
    void Register(Cache app) {
        this.app.MapGet("/items", () => "ok");
    }
}
