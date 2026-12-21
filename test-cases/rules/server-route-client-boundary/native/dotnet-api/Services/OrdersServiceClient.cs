using System.Net.Http;

namespace Api.Services;

public class OrdersServiceClient
{
    public Task FetchAsync(HttpClient http) => http.GetAsync("/api/orders");
}
