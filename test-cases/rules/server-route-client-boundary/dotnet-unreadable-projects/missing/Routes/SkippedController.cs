using System.Net.Http;
using System.Threading.Tasks;

namespace Missing.Routes;

[ApiController]
public class SkippedController
{
    [HttpGet("/missing")]
    public async Task<string> Fetch(string url)
    {
        using var client = new HttpClient();
        return await client.GetStringAsync(url);
    }
}
