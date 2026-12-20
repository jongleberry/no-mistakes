using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

static void MapOrderRoutes(RouteGroupBuilder group)
{
    group.MapPost("/orders", CreateOrder);
}

var api = app.MapGroup("/api");
var v1 = api.MapGroup("/v1");
MapOrderRoutes(v1);
MoreRoutes.Register(v1);

string dynPrefix = GetPrefix();
app.MapGroup(dynPrefix).MapGet("/ignored", CreateOrder);

var notARouter = new CustomClient();
notARouter.MapGet("/ignored-client", CreateOrder);

static string CreateOrder() => "created";
static string GetPrefix() => "/dyn";

static class MoreRoutes
{
    public static void Register(RouteGroupBuilder group)
    {
        group.MapGet("/extra", GetExtra);
    }

    static string GetExtra() => "ok";
}
