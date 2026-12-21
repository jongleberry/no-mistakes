namespace CleanApp;

public static class Program
{
    public static void Map(WebApplication app)
    {
        app.MapGet("/broken", BrokenHandlers.HandleBroken);
    }
}
