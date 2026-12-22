// no-mistakes-disable-file server-route-client-boundary
class Routes : BaseRoutes {
    void Register() {
        App.MapGet("/items", List);
    }
}
