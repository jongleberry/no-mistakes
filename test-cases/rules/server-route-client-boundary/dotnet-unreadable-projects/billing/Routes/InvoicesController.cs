using System.Net.Http;
using System.Threading.Tasks;

namespace Billing.Routes;

[ApiController]
public class InvoicesController
{
    [HttpGet("/invoices")]
    public async Task<string> ListInvoices(string upstreamUrl)
    {
        using var client = new HttpClient();
        return await client.GetStringAsync(upstreamUrl);
    }
}
