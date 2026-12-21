using System.Net.Http;

namespace DotnetService;

public class TsBackendClient
{
    public Task FetchAsync(HttpClient http) => http.GetAsync("/api/ts-items/42");
}
