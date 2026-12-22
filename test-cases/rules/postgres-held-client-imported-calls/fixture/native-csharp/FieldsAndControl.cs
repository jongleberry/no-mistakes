using System;
using System.Threading;
using System.Threading.Tasks;
using Npgsql;
using Courier;

public class FieldsAndControl
{
    private readonly NpgsqlDataSource _dataSource;
    private readonly NonPoolClient _otherClient;
    private readonly object _gate = new object();

    public async Task FieldAndThisPool()
    {
        var conn = await _dataSource.OpenConnectionAsync();
        await Courier.SendAsync();
        this._dataSource.CreateCommand();
        await conn.DisposeAsync();
        await Courier.SendAsync();
    }

    public async Task NonPoolFieldClean()
    {
        var handle = await _otherClient.OpenConnectionAsync();
        await Courier.SendAsync();
    }

    public async Task UnannotatedFactoryPool()
    {
        var ds = LoadDataSource();
        var conn = await ds.OpenConnectionAsync();
        await Courier.SendAsync();
        await ds.OpenConnectionAsync();
        await conn.DisposeAsync();
    }

    public async Task UnawaitedAsyncReleaseVsSync(NpgsqlDataSource pool)
    {
        var c1 = await pool.OpenConnectionAsync();
        _ = c1.DisposeAsync();
        await Courier.SendAsync();
        await c1.DisposeAsync();

        var c2 = await pool.OpenConnectionAsync();
        _ = c2.CloseAsync();
        await Courier.SendAsync();
        await c2.CloseAsync();

        var c3 = await pool.OpenConnectionAsync();
        c3.Dispose();
        await Courier.SendAsync();

        var c4 = await pool.OpenConnectionAsync();
        c4.Close();
        await Courier.SendAsync();
    }

    public async Task ControlStatementsWhileHeld(NpgsqlDataSource pool, int kind, bool flag)
    {
        var conn = await pool.OpenConnectionAsync();
        switch (kind)
        {
            case 1:
                await Courier.SendAsync();
                break;
            default:
                break;
        }
        do
        {
            await Courier.SendAsync();
        } while (flag);
        lock (_gate)
        {
            Courier.Send();
        }
        await conn.DisposeAsync();
    }

    private Task SendArrow() => Courier.SendAsync();

    private async Task UsingScopeThenQuery(NpgsqlDataSource a, NpgsqlDataSource b)
    {
        {
            await using var conn = await a.OpenConnectionAsync();
        }
        b.CreateCommand();
    }

    public async Task ArrowHelperAndUsingForms(NpgsqlDataSource pool)
    {
        await UsingScopeThenQuery(pool, pool);

        var existing = await pool.OpenConnectionAsync();
        await using (existing)
        {
            await SendArrow();
            using (var r = await Courier.SendAsync())
            {
                _ = r;
            }
            using (await Courier.SendAsync())
            {
            }
        }
        await Courier.SendAsync();

        await using (await pool.OpenConnectionAsync())
        {
            await Courier.SendAsync();
        }
        await Courier.SendAsync();
    }

    public async Task ExternalBuildVsPoolBuilder(NpgsqlDataSource pool)
    {
        await using (var conn = await pool.OpenConnectionAsync())
        {
            await Courier.Build();
        }
        await Courier.Build();

        var builder = new NpgsqlDataSourceBuilder("Host=example.invalid");
        var ds = builder.Build();
        await using (var conn = await ds.OpenConnectionAsync())
        {
            await Courier.SendAsync();
        }
    }
}
