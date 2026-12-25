using System.Threading.Tasks;
using Npgsql;

namespace Acme.Api;

public class Tenants
{
    private readonly ITenantSource _tenants;

    public Tenants(ITenantSource tenants)
    {
        _tenants = tenants;
    }

    public async Task<int> CountAsync()
    {
        await using NpgsqlConnection connection = await _tenants.OpenConnectionAsync();
        return connection.ProcessID;
    }
}
