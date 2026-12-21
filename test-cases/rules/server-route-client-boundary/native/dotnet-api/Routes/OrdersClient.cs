using System.Net.Http;

namespace Api.Routes;

public class OrdersClient
{
    private readonly HttpClient _http;

    public OrdersClient(HttpClient http) => _http = http;

    public async Task FetchAsync(string id, string path)
    {
        await _http.GetAsync($"/api/orders/{id}");
        var req = new HttpRequestMessage(HttpMethod.Post, path);
        await _http.SendAsync(req);
    }
}
