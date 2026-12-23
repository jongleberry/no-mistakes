using System.Net.Http;

namespace DotnetProxy;

public static class ProxyApi
{
    public static void Map(WebApplication app, HttpClient http)
    {
        app.MapGet("/api/proxy/items", () => FetchDirect(http));
        app.MapGet("/api/proxy/helper/items", () => ProxyHelper.FetchThroughHelper(http));
    }

    private static async System.Threading.Tasks.Task FetchDirect(HttpClient http)
    {
        _ = await http.GetAsync("/api/items/1");
    }
}
