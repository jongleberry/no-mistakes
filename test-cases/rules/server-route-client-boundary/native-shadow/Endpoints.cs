class Handler {
    static readonly HttpClient Http = new();
    void Run(WebApplication app, IServiceProvider services, string url) {
        app.UseEndpoints(routes => routes.MapGet("/items", () => "items"));
        Handler.Http.GetAsync(url);
        services.GetRequiredService<IHttpClientFactory>().CreateClient().GetAsync(url);
        var factory = services.GetService<IHttpClientFactory>();
        var client = factory.CreateClient();
        client.PostAsync(url, null);
        Other.Http.GetAsync(url);
    }
}
