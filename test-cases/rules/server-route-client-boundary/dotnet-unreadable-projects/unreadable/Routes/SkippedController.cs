using System.Net.Http;
using System.Threading.Tasks;

namespace Unreadable.Routes;

[ApiController]
public class SkippedController
{
    [HttpGet("/unreadable")]
    public async Task<string> Fetch(string url)
    {
        using var client = new HttpClient();
        return await client.GetStringAsync(url);
    }
}
