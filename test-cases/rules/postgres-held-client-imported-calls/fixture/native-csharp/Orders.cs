using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

public class OrderService
{
    private async Task Reserve(NpgsqlDataSource pool)
    {
        await using var second = await pool.OpenConnectionAsync();
    }

    public async Task SameAndDistinct(NpgsqlDataSource primary, NpgsqlDataSource other)
    {
        var conn = await primary.OpenConnectionAsync();
        conn.CreateCommand();
        await other.OpenConnectionAsync();
        await primary.OpenConnectionAsync();
        await conn.DisposeAsync();
        await Courier.SendAsync();
    }

    public async Task EqualDsnDistinctPools()
    {
        var first = NpgsqlDataSource.Create("Host=example.invalid;Database=orders");
        var second = NpgsqlDataSource.Create("Host=example.invalid;Database=orders");
        await using (var conn = await first.OpenConnectionAsync())
        {
            await second.OpenConnectionAsync();
        }
        await Courier.SendAsync();
    }

    public async Task ScopedAndTryFinally(NpgsqlDataSource pool)
    {
        await using (var conn = await pool.OpenConnectionAsync())
        {
            await Courier.SendAsync();
        }
        await Courier.SendAsync();

        var manual = await pool.OpenConnectionAsync();
        try
        {
            manual.CreateCommand();
        }
        finally
        {
            await manual.DisposeAsync();
        }
        await Courier.SendAsync();
    }

    public async Task UsingDeclarationBlock(NpgsqlDataSource pool)
    {
        {
            await using var conn = await pool.OpenConnectionAsync();
            await Courier.SendAsync();
        }
        await Courier.SendAsync();
    }

    public async Task OneArmAndAmbiguousRelease(NpgsqlDataSource pool, NpgsqlDataSource other, bool flag)
    {
        var conn = await pool.OpenConnectionAsync();
        if (flag)
        {
            await conn.DisposeAsync();
        }
        await Courier.SendAsync();

        var c1 = await pool.OpenConnectionAsync();
        var c2 = await other.OpenConnectionAsync();
        var target = c1;
        if (flag)
        {
            target = c2;
        }
        await target.DisposeAsync();
        await pool.OpenConnectionAsync();
    }

    public async Task HelperAliasAndUncertain(NpgsqlDataSource pool, NpgsqlDataSource other)
    {
        var conn = await pool.OpenConnectionAsync();
        var alias = Reserve;
        await alias(other);
        await alias(pool);
        await Ledger.AuditAsync(pool);
        NpgsqlDataSource opaque = Ledger.LoadPool();
        await opaque.OpenConnectionAsync();
        await conn.DisposeAsync();
    }

    private async Task Notify(Courier.Client client)
    {
        await client.SendAsync();
    }

    public async Task BranchesAndLoops(NpgsqlDataSource pool, Courier.Client client, bool flag)
    {
        var built = new NpgsqlDataSourceBuilder("Host=example.invalid").Build();
        var c0 = await built.OpenConnectionAsync();
        await c0.DisposeAsync();

        var conn = await pool.OpenConnectionAsync();
        if (flag)
        {
            await conn.DisposeAsync();
            return;
        }
        else
        {
            await conn.DisposeAsync();
        }
        await Courier.SendAsync();

        var c2 = await pool.OpenConnectionAsync();
        while (flag)
        {
            await c2.DisposeAsync();
        }
        try
        {
            await Notify(client);
        }
        catch (Exception)
        {
        }
        using (var span = Ledger.Span())
        {
            span.Mark();
        }
        await c2.DisposeAsync();
        await Courier.SendAsync();
    }
}
