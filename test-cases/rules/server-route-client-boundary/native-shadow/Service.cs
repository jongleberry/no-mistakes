using System.Net.Http;

class Service(HttpClient injected) {
    readonly IHttpClientFactory factory;
    readonly HttpClient client = new();
    void Load(Cache client, Cache factory, string url) {
        _ = client.GetAsync(url);
        _ = this.client.GetAsync(url);
        _ = injected.GetAsync(url);
        _ = this.factory.CreateClient("api").GetAsync(url);
    }
}
