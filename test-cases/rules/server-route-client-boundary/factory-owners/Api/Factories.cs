namespace Api;
class Inherited : BaseRoutes {
    void Run(string url) {
        Factory.CreateClient().GetAsync(url);
        var client = Factory.CreateClient("items");
        client.GetAsync(url);
    }
}
class Primary(IHttpClientFactory factory) {
    void Run(string url) {
        factory.CreateClient().GetAsync(url);
        var client = factory.CreateClient();
        client.GetAsync(url);
    }
}
class Field {
    readonly IHttpClientFactory factory;
    void Run(string url) {
        this.factory.CreateClient().GetAsync(url);
        var client = factory.CreateClient();
        client.GetAsync(url);
    }
}
class Endpoints {
    void Register(WebApplication app) {
        app.MapGet("/items", (IHttpClientFactory factory, string url) => {
            factory.CreateClient().GetAsync(url);
            var client = factory.CreateClient();
            return client.GetAsync(url);
        });
    }
}
