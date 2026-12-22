using Microsoft.AspNetCore.Builder;

public static class Orders
{
    public static void MapOrders(WebApplication app)
    {
        app.MapGet("/orders", () => "Open");
    }
}
