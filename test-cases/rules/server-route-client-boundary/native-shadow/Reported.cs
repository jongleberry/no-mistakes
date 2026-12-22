class Routes {
    async Task Configure(WebApplication app, IServiceProvider services, string url) {
        app.MapGet("/", handler);
        var client = services.GetRequiredService<HttpClient>();
        await client.GetAsync(url);
    }
}
