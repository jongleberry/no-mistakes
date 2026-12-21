namespace DotnetService.Routes;

public static class Orders
{
    public static void Map(WebApplication app)
    {
        app.MapGet("/api/dotnet-orders/{id}", GetOrder);
    }

    private static string GetOrder(string id) => id;
}
