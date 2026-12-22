class Routes : BaseRoutes {
    void Register() {
        App.MapGet("/items", List); // no-mistakes-disable-line server-route-client-boundary
    }
}
