namespace Api.CustomMapFolder;

public class CustomRouter
{
    public void MapGet(string path, object handler) {}
}

public static class NonAspNetRoutes
{
    [Custom.HttpGet]
    public static void Register(CustomRouter router, string path)
    {
        router.MapGet(path, "ok");
    }
}
