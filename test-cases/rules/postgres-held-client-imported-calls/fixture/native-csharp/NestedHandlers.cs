// What can fail without a call, nested handlers for one type, and where a connection is declared.
using System;
using System.Collections.Generic;
using System.Data;
using System.Threading.Tasks;
using Npgsql;

public class NestedHandlers
{
    public async Task AwaitedTask(NpgsqlDataSource pool, Task ready)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            await ready;
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task AwaitedTaskWithResult(NpgsqlDataSource pool, Task<int> total)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            var count = await total.ConfigureAwait(false);
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task IndexedUpdate(NpgsqlDataSource pool, int[] totals)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            totals[0] += 1;
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task AwaitedStream(NpgsqlDataSource pool, IAsyncEnumerable<int> rows)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            await foreach (var row in rows) { }
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task UndecidedProperty(NpgsqlDataSource pool, Order order)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            var state = order.State;
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task UndecidedLock(NpgsqlDataSource pool, object gate)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            lock (gate) { }
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task NothingCanFailClean(NpgsqlDataSource pool, int[] rows)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            var found = rows; var count = 0; if (count == 1) { found = null; }
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync();
        }
    }

    public async Task SameTypeClean(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await conn.ReloadTypesAsync();
                }
                catch (NpgsqlException)
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (NpgsqlException error) when (error.IsTransient)
        {
            await Courier.SendAsync();
        }
    }

    public async Task InnerFilter(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await conn.ReloadTypesAsync();
                }
                catch (NpgsqlException error) when (error.IsTransient)
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task WiderType(NpgsqlDataSource pool, int[] ids)
    {
        try
        {
            foreach (var id in ids)
            {
                var conn = await pool.OpenConnectionAsync();
                try
                {
                    await conn.ReloadTypesAsync();
                }
                catch (NpgsqlException)
                {
                    await conn.DisposeAsync();
                    throw;
                }
                await conn.DisposeAsync();
            }
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task HandlerUsesConnection(NpgsqlDataSource pool)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            try
            {
                await conn.ReloadTypesAsync();
            }
            catch (Exception)
            {
                await conn.ReloadTypesAsync();
            }
            await conn.DisposeAsync();
        }
        catch (Exception)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task OpensDeclaredConnection(NpgsqlDataSource pool)
    {
        await using var conn = pool.CreateConnection();
        try
        {
            await conn.OpenAsync();
            await conn.ReloadTypesAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }

    public async Task OpensInBranch(NpgsqlDataSource pool, bool ready)
    {
        await using var conn = pool.CreateConnection();
        if (ready)
        {
            await conn.OpenAsync();
        }
        await Courier.SendAsync(); // reported: external-call
    }

    public async Task OpensInsideUsing(NpgsqlDataSource pool)
    {
        await using (var conn = pool.CreateConnection())
        {
            try
            {
                await conn.OpenAsync();
                await conn.ReloadTypesAsync();
            }
            catch (NpgsqlException)
            {
                await Courier.SendAsync(); // reported: external-call
            }
        }
        await Courier.SendAsync();
    }

    public async Task DeclaresInTryClean(NpgsqlDataSource pool)
    {
        try
        {
            await using var conn = pool.CreateConnection();
            await conn.OpenAsync();
            await conn.ReloadTypesAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
        }
    }

    // The connection cannot conflict with itself.
    public async Task OpensWhenClosedClean(NpgsqlDataSource pool, int[] ids)
    {
        await using var conn = pool.CreateConnection();
        foreach (var id in ids)
        {
            if (conn.State != ConnectionState.Open) await conn.OpenAsync();
            if (conn.State != ConnectionState.Open) await conn.OpenAsync();
        }
    }

    // The first connection stays open until the method ends, not only in the block that opens it.
    public async Task OpensSecondWhenClosed(NpgsqlDataSource pool)
    {
        await using var first = pool.CreateConnection();
        await using var second = pool.CreateConnection();
        if (first.State != ConnectionState.Open)
        {
            await first.OpenAsync();
        }
        if (second.State != ConnectionState.Open)
        {
            await second.OpenAsync(); // reported: held-pool-query
        }
    }

    public async Task SameTypeWithPropertyClean(NpgsqlDataSource pool, Order order)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            try
            {
                await Orders.SaveAsync(conn, order.Id);
            }
            catch (NpgsqlException)
            {
                await conn.DisposeAsync();
                throw;
            }
            await conn.DisposeAsync();
        }
        catch (NpgsqlException)
        {
            await Courier.SendAsync();
        }
    }

    public async Task OtherTypeWithProperty(NpgsqlDataSource pool, Order order)
    {
        try
        {
            var conn = await pool.OpenConnectionAsync();
            try
            {
                await Orders.SaveAsync(conn, order.Id);
            }
            catch (NpgsqlException)
            {
                await conn.DisposeAsync();
                throw;
            }
            await conn.DisposeAsync();
        }
        catch (TimeoutException)
        {
            await Courier.SendAsync(); // reported: external-call
        }
    }
}
