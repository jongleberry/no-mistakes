using System.Threading.Tasks;
using Courier;

public class NoDriverDynamic
{
    public async Task DynamicWithoutDriver()
    {
        var c = await GetPool().OpenConnectionAsync();
        await Courier.SendAsync();
        await c.DisposeAsync();
    }
}
