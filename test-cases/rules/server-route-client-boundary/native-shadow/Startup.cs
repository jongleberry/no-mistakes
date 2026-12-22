class Startup {
    void Configure(IApplicationBuilder app) {
        app.UseRouting().UseEndpoints(endpoints => endpoints.MapGet("/items", List));
    }
}
