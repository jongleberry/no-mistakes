using System.Net.Http;

namespace Api.Routes;

public class CustomFactory
{
    public UnrelatedStore CreateClient(string name) => new();
}

public class PrecisionCounter
{
    private readonly HttpClient _http;

    public PrecisionCounter(HttpClient http) => _http = http;

    public Task ShadowedParamAsync(UnrelatedStore _http) => _http.GetAsync("/api/orders");

    public Task CustomFactoryAsync(CustomFactory factory, string key)
    {
        var store = factory.CreateClient("api");
        return store.GetAsync(key);
    }
}
