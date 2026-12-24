using System.Net.Http;

namespace DotnetProxy;

public static class ProxyApi
{
    public static void Map(WebApplication app, HttpClient http)
    {
        app.MapGet("/api/proxy/items", FetchDirect);
        app.MapGet("/api/proxy/helper/items", ProxyHelper.FetchThroughHelper);
    }

    private static async System.Threading.Tasks.Task FetchDirect()
    {
        var http = new HttpClient();
        _ = await http.GetAsync("/api/items/1");
    }
}
