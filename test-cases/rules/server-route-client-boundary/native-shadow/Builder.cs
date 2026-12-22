class Routes {
    WebApplicationBuilder builder { get; }
    void Register(Cache builder) {
        this.builder.Build().MapGet("/items", () => "ok");
    }
}
