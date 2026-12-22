namespace Api;
class ExternalPrimary(ExternalFactory factory) {
    void Run(string url) {
        factory.CreateClient().GetAsync(url);
        var client = factory.CreateClient();
        client.GetAsync(url);
    }
}
class ExternalField {
    readonly ExternalFactory factory;
    void Run(string url) {
        this.factory.CreateClient().GetAsync(url);
        var client = factory.CreateClient();
        client.GetAsync(url);
    }
}
class ExternalEndpoints {
    void Register(WebApplication app) {
        app.MapGet("/external", (ExternalFactory factory, string url) => {
            factory.CreateClient().GetAsync(url);
            var client = factory.CreateClient();
            return client.GetAsync(url);
        });
    }
}
