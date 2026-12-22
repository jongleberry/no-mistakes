namespace Local;
class Inherited : BaseRoutes {
    void Run(string url) {
        Factory.CreateClient().GetAsync(url);
        var client = Factory.CreateClient("items");
        client.GetAsync(url);
    }
}
class Primary(CustomFactory factory) {
    void Run(string url) {
        factory.CreateClient().GetAsync(url);
        var client = factory.CreateClient();
        client.GetAsync(url);
    }
}
class Field {
    readonly CustomFactory factory;
    void Run(string url) {
        this.factory.CreateClient().GetAsync(url);
        var client = factory.CreateClient();
        client.GetAsync(url);
    }
}
class Endpoints {
    void Register(WebApplication app) {
        app.MapGet("/items", (CustomFactory factory, string url) => {
            factory.CreateClient().GetAsync(url);
            var client = factory.CreateClient();
            return client.GetAsync(url);
        });
    }
}
class BaseRoutes {
    protected CustomFactory Factory { get; }
}
class CustomFactory {
    public UnrelatedStore CreateClient(string name = "") => new();
}
class UnrelatedStore {
    public Task GetAsync(string key) => Task.CompletedTask;
}
