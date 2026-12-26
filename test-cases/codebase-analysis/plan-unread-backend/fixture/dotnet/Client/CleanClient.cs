using System.Net.Http;

namespace ShopClient;

public class CleanClient
{
    public Task LoadAsync(HttpClient http) => http.GetAsync("/api/clean");
}
