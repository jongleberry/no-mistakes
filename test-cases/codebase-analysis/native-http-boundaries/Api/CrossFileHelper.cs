using Microsoft.AspNetCore.Builder;

public static class CrossFileHelper
{
    public static void Register(RouteGroupBuilder group)
    {
        group.MapGet("/cross-file", HandleCrossFile);
    }

    static string HandleCrossFile() => "cross";
}
