using System.Net.Http;
using System.Threading.Tasks;

namespace Billing.Routes;

[ApiController]
[Route("api/invoices")]
public class InvoicesController
{
    [HttpGet]
    public async Task<string> List(HttpClient client, string upstreamUrl)
    {
        return await client.GetStringAsync(upstreamUrl);
    }
}
