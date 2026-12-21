using System;
using System.Threading.Tasks;
using Npgsql;
using Courier;

public class ReviewCases
{
    private async Task ReserveOverload(NpgsqlDataSource pool)
    {
        await using var second = await pool.OpenConnectionAsync();
    }

    private Task ReserveOverload(string label)
    {
        return Task.CompletedTask;
    }

    public async Task ConfigureAwaitAcquire(NpgsqlDataSource pool)
    {
        await using var conn = await pool.OpenConnectionAsync().ConfigureAwait(false);
        await Courier.SendAsync();
    }

    public async Task ConfigureAwaitUsingBlock(NpgsqlDataSource pool)
    {
        await using (var conn = await pool.OpenConnectionAsync().ConfigureAwait(false))
        {
            await Courier.SendAsync();
        }
        await Courier.SendAsync();
    }

    public async Task CatchBeforeFinally(NpgsqlDataSource pool)
    {
        var conn = await pool.OpenConnectionAsync();
        try
        {
            conn.CreateCommand();
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
        finally
        {
            await conn.DisposeAsync();
        }
    }

    public async Task OverloadAndNestedAndControl(NpgsqlDataSource pool, bool flag)
    {
        var conn = await pool.OpenConnectionAsync();
        await ReserveOverload(pool);
        Sink(await Courier.SendAsync());
        if (await Courier.ShouldSendAsync())
        {
        }
        if (flag)
        {
            throw BuildError(await Courier.SendAsync());
        }
        await conn.DisposeAsync();
    }

    public async Task<int> ReturnOperand(NpgsqlDataSource pool)
    {
        var conn = await pool.OpenConnectionAsync();
        return await Courier.SendAsync();
    }

    public async Task ForAndForeachLoops(NpgsqlDataSource pool, int[] items)
    {
        var conn = await pool.OpenConnectionAsync();
        for (var i = 0; i < items.Length; i++)
        {
            await Courier.SendAsync();
        }
        foreach (var item in items)
        {
            _ = item;
        }
        await conn.DisposeAsync();
    }
}
