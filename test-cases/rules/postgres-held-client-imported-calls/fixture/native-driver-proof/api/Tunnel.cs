using System.Threading.Tasks;
using Acme.Devices;

namespace Acme.Api;

// Unlike an NpgsqlDataSource, a device hub has no pool.
public class Tunnel
{
    private readonly IDeviceHub _hub;

    public Tunnel(IDeviceHub hub)
    {
        _hub = hub;
    }

    public async Task PingAsync()
    {
        await using var link = await _hub.OpenConnectionAsync();
        await link.SendAsync("ping");
    }
}
