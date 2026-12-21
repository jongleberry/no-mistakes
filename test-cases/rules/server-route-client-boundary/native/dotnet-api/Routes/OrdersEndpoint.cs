namespace Api.Routes;

public static class OrdersEndpoint
{
    public static void Map(WebApplication app)
    {
        app.MapGet("/api/orders/{id}", (string id) => id);
    }
}
