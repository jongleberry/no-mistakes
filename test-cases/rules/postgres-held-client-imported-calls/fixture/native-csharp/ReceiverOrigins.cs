// Receiver-origin matrix for C# held-client analysis.
//
// | Origin                  | Example                                        | Expected                    |
// |-------------------------|------------------------------------------------|-----------------------------|
// | Typed parameter         | NpgsqlDataSource pool / NpgsqlDataSource?      | proven pool (external-call) |
// | Field                   | private readonly NpgsqlDataSource _pool        | proven pool (external-call) |
// | Constructor             | NpgsqlDataSource.Create / Builder.Build        | proven pool (external-call) |
// | Proven non-pool         | SemaphoreSlim gate (System.Threading)          | clean                       |
// | Factory                 | var other = LoadDataSource(); other.CreateCommand() | unanalyzable           |
// | Import                  | ExternalRegistry.SharedPool.OpenConnectionAsync | unanalyzable               |
// | Interface / Object / Alias | IPool / object / dynamic / UnknownPool      | unanalyzable                |
// | Untyped                 | var u = LoadDataSource(); u.OpenConnectionAsync | unanalyzable               |
// | Same-named non-driver   | new FakeNpgsqlDataSourceBuilder().Build()      | unanalyzable                |

using System;
using System.Threading;
using System.Threading.Tasks;
using Npgsql;
using Courier;

public interface IPool
{
    Task<object> OpenConnectionAsync();
}

public class ReceiverOrigins
{
    private readonly NpgsqlDataSource _pool;
    private readonly IPool _ifacePool;
    private readonly SemaphoreSlim _sem = new SemaphoreSlim(1);

    public async Task TypedAndFieldOrigins(NpgsqlDataSource? optPool)
    {
        await using (var conn = await optPool.OpenConnectionAsync())
        {
            var other = LoadDataSource();
            other.CreateCommand();
            await Courier.SendAsync();
        }
        await using (var conn = await _pool.OpenConnectionAsync())
        {
            await Courier.SendAsync();
        }
    }

    public async Task ProvenNonPoolClean(SemaphoreSlim gate)
    {
        await gate.OpenConnectionAsync();
        await _sem.OpenConnectionAsync();
        await Courier.SendAsync();
    }

    public async Task UncertainOrigins(IPool iface, object obj, dynamic dyn)
    {
        await iface.OpenConnectionAsync();
        await _ifacePool.OpenConnectionAsync();
        await obj.OpenConnectionAsync();
        await dyn.OpenConnectionAsync();
        await ExternalRegistry.SharedPool.OpenConnectionAsync();

        var fake = new FakeNpgsqlDataSourceBuilder("x").Build();
        await fake.OpenConnectionAsync();
        await Courier.SendAsync();
    }
}
