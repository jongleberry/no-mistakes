using Microsoft.AspNetCore.Builder;

var builder = WebApplication.CreateBuilder(args);
var app = builder.Build();

string dynPrefix = GetPrefix();
app.MapGroup(dynPrefix).MapGet("/direct-dynamic", HandleDirect);
FallbackHelper.RegisterFallback(app.MapGroup(dynPrefix));

app.MapGet("/named-handler", HandleNamed);
app.MapGet("/inline-lambda", () => "ok");

SameFileHelper.RegisterSameFile(app.MapGroup("/api/v1"));
CrossFileHelper.Register(app.MapGroup("/api/v1"));

static string GetPrefix() => "/dyn";
static string HandleDirect() => "direct";
static string HandleNamed() => "named";

static class FallbackHelper
{
    public static void RegisterFallback(RouteGroupBuilder group)
    {
        group.MapGet("/helper-fallback", HandleFallback);
    }

    static string HandleFallback() => "fallback";
}

static class SameFileHelper
{
    public static void RegisterSameFile(RouteGroupBuilder group)
    {
        group.MapGet("/same-file", HandleSameFile);
    }

    static string HandleSameFile() => "same";
}
