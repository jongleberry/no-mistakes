class Routes : BaseRoutes {
    void Register() {
        App.MapGet("/items", List);
    }
}
