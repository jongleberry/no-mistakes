namespace Ledger.CleanRoutes;

[ApiController]
[Route("api/health")]
public class HealthController
{
    [HttpGet]
    public string Get() => "ok";
}
