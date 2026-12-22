class Other {
    void Configure(Custom app) {
        app.MapGroup("/items").RequireCors().MapGet("/", List);
        app.UseRouting().UseEndpoints(e => e.MapGet("/", List));
    }
}
