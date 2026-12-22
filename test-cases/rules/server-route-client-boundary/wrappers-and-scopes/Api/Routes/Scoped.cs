using System.Net.Http;
namespace Api;
class ScopedEndpoints {
    async Task Run(WebApplication app, HttpClient[] clients, string url) {
        app.MapGet("/items", List);
        using (var client = new HttpClient()) {
            await client.GetAsync(url);
        }
        await using (var client = new HttpClient()) {
            await client.PostAsync(url, null);
        }
        await using var scoped = new HttpClient();
        await scoped.DeleteAsync(url);
        foreach (HttpClient client in clients) {
            await client.PutAsync(url, null);
        }
    }
}
