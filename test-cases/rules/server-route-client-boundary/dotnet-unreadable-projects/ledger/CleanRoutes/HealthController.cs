namespace Ledger.CleanRoutes;

[ApiController]
public class HealthController
{
    [HttpGet("/health")]
    public string Check() => "ok";
}
