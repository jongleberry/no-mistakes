using System.Net.Http;

namespace Latin1Client;

public class Latin1ApiClient
{
    public Task LoadAsync(HttpClient http) => http.GetAsync("/api/latin1");
}
