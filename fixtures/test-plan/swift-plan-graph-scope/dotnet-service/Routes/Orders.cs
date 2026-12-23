using System.Net.Http;

namespace DotnetService.Routes;

public static class Orders
{
    public static void Map(WebApplication app, HttpClient http)
    {
        _ = http.GetAsync("/api/items/42");
    }

    private static string GetOrder(string id) => id;
}
