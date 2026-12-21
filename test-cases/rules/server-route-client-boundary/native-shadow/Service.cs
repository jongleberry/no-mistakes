using System.Net.Http;

class Service(HttpClient injected) {
    readonly HttpClient client = new();
    void Load(Cache client, string url) {
        _ = client.GetAsync(url);
        _ = this.client.GetAsync(url);
        _ = injected.GetAsync(url);
    }
}
