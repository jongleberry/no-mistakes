using System.Net.Http;
using System.Threading.Tasks;

public class HeadClient
{
    private readonly HttpClient _http = new();

    public Task ProbeAsync()
    {
        var req = new HttpRequestMessage(HttpMethod.Head, "/named");
        return _http.SendAsync(req);
    }
}
