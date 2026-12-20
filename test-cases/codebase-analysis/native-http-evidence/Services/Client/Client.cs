using System.Net.Http;
using System.Threading.Tasks;

public class OrdersClient
{
    private readonly HttpClient _client = new();

    public async Task RunAsync()
    {
        await _client.GetAsync("/api/v1/orders");
        var req = new HttpRequestMessage(HttpMethod.Post, "/api/v1/orders");
        await _client.SendAsync(req);
        var bad = new HttpRequestMessage(HttpMethod.Delete, "/api/v1/orders");
        await _client.SendAsync(bad);
        await _client.GetAsync("https://example.invalid/api/v1/orders");
    }
}
