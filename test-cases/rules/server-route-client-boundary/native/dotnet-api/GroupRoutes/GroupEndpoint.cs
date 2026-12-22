namespace Api.GroupRoutes;

public static class GroupEndpoint
{
    public static void Map(IEndpointRouteBuilder endpoints, string path)
    {
        var group = endpoints.MapGroup("/api/v2");
        group.MapGet(path, () => "ok");
    }
}
