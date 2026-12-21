class Startup {
    void Configure(IApplicationBuilder app) {
        app.UseEndpoints(endpoints => endpoints.MapGet("/items", List));
    }
}
