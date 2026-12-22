using System.Net.Http;

namespace Api.GroupRoutes;

public class GroupClient
{
    public Task FetchAsync(IHttpClientFactory factory, string url)
    {
        var http = factory.CreateClient("v2");
        return http.GetAsync(url);
    }
}
